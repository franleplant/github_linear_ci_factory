// By which way each sort of thing reaches someone (NAV-4).
import { Link } from "react-router";
import { RotateCcw } from "lucide-react";
import { Fragment, useEffect, useId, useState } from "react";
import { useAct, useRead } from "../../api/client";
import type { NoticeRoutes, Ops, RouteShown } from "../../api/ops.gen";
import { fullTime, moment, t } from "../../text";
import { Loaded, RefusalText, Section, usePrefs } from "../../ui";
import { StandIn } from "../chat/Holding";
import { Devices } from "./Devices";
import { canNotify, mayNotify, useMayNotify } from "./notify";
import { kinds, sources } from "./words";

type InboxSettings = Ops["inbox.settings"]["output"];

const ways = (): [keyof NoticeRoutes, string][] => [
  ["app", t("Inbox")],
  ["browser", t("Browser")],
  ["email", t("Email")],
  ["summary", t("Summary")],
];

function Browser() {
  const now = useMayNotify();
  if (!canNotify) return <p className="muted">{t("This browser cannot show notifications.")}</p>;
  if (now === "granted") return <p className="muted">{t("This browser shows notifications while Plumbline is open in a tab.")}</p>;
  if (now === "denied") return <p className="muted">{t("This browser was told not to show notifications from Plumbline. Allow them in its settings for this site.")}</p>;
  return (
    <div className="notice boxed">
      <strong>{t("This browser does not show notifications yet")}</strong>
      <button type="button" className="button" onClick={() => void mayNotify()}>
        {t("Allow notifications")}
      </button>
    </div>
  );
}

type Way = Pick<RouteShown, "kind" | "source" | "routes">;
function Table(p: { settings: InboxSettings }) {
  const act = useAct("inbox.choose");
  const names = kinds();
  const from = sources();
  // What was pressed shows at once, and what the server says counts once it says the same.
  const [pressed, setPressed] = useState<Way[]>([]);
  const id = (r: Pick<RouteShown, "kind" | "source">) => `${r.kind} ${r.source}`;
  const set = (rows: Way[]) => {
    setPressed(rows);
    act.mutate({ routes: rows.map(({ kind, source, routes }) => ({ kind, source, routes })) }, { onError: () => setPressed([]) });
  };
  // Not as soon as the server answers, because what is read again after that takes a moment more.
  const isKnown = pressed.length > 0 && pressed.every((x) => p.settings.routes.some((r) => id(r) === id(x) && ways().every(([way]) => r.routes[way] === x.routes[way])));
  useEffect(() => {
    if (isKnown) setPressed([]);
  }, [isKnown]);
  // One line for each kind. Who it comes from makes a difference to few, and opens.
  const { full } = usePrefs();
  const [turned, setTurned] = useState<RouteShown["kind"][]>([]);
  const toggle = (kind: RouteShown["kind"]) => setTurned((now) => (now.includes(kind) ? now.filter((k) => k !== kind) : [...now, kind]));
  const all = ways();
  const groups = [...new Set(p.settings.routes.map((r) => r.kind))];
  const opened = groups.filter((k) => turned.includes(k) !== full);
  return (
    <div className="stacked">
      <div className="inbox-ways">
        <table>
          <thead>
            <tr>
              <td />
              {all.map(([way, name]) => (
                <th key={way} scope="col">
                  {name}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {groups.map((kind) => {
              const each = p.settings.routes.filter((r) => r.kind === kind).map((r) => ({ ...r, routes: pressed.find((x) => id(x) === id(r))?.routes ?? r.routes }));
              const isOpen = opened.includes(kind);
              return (
                <Fragment key={kind}>
                  <tr className="inbox-way">
                    <th scope="row">
                      <button type="button" className="inline-choice" aria-expanded={isOpen} title={t("By who it comes from")} onClick={() => toggle(kind)}>
                        {names[kind].name}
                      </button>{" "}
                      <span className="muted small">{names[kind].about}</span>
                    </th>
                    {all.map(([way, name]) => {
                      const on = each.filter((r) => r.routes[way]).length;
                      return (
                        <td key={way}>
                          {on > 0 && on < each.length ? (
                            <button type="button" className="inline-choice small" aria-expanded={isOpen} aria-label={t("{kind}: {way}, some", { kind: names[kind].name, way: name })} onClick={() => toggle(kind)}>
                              {t("Some")}
                            </button>
                          ) : (
                            <label>
                              <input type="checkbox" checked={on > 0} disabled={act.isPending} onChange={(e) => set(each.map((r) => ({ ...r, routes: { ...r.routes, [way]: e.target.checked } })))} />
                              <span className="unseen">{t("{kind}: {way}", { kind: names[kind].name, way: name })}</span>
                            </label>
                          )}
                        </td>
                      );
                    })}
                  </tr>
                  {isOpen &&
                    each.map((r) => {
                      const { routes } = r;
                      return (
                        <tr key={r.source}>
                          <th scope="row">{from[r.source]}</th>
                          {all.map(([way, name]) => (
                            <td key={way}>
                              <label>
                                <input type="checkbox" checked={routes[way]} disabled={act.isPending} onChange={(e) => set([{ ...r, routes: { ...routes, [way]: e.target.checked } }])} />
                                <span className="unseen">{t("{kind}, {source}: {way}", { kind: names[kind].name, source: from[r.source], way: name })}</span>
                              </label>
                            </td>
                          ))}
                        </tr>
                      );
                    })}
                </Fragment>
              );
            })}
          </tbody>
        </table>
      </div>
      <RefusalText error={act.error} />
      {p.settings.routes.some((r) => r.chosen) && (
        <button type="button" className="button" onClick={() => act.mutate({ reset: true })}>
          <RotateCcw aria-hidden="true" />
          {t("Set these back to how they began")}
        </button>
      )}
    </div>
  );
}

const here = Intl.DateTimeFormat().resolvedOptions().timeZone;
function Daily(p: { settings: InboxSettings }) {
  const act = useAct("inbox.choose");
  const id = useId();
  const { summary, next_summary: next } = p.settings;
  const zones = [...new Set([here, summary.zone, "UTC", ...Intl.supportedValuesOf("timeZone")])];
  const hour = (h: number) => moment(h * 3_600_000, { hour: "numeric", minute: "2-digit", timeZone: "UTC" });
  return (
    <Section title={t("Summary by email")}>
      <p className="muted">{t("One email with what is still open by then. No email if there is nothing.")}</p>
      <div className="side-by-side inbox-daily">
        <div className="field">
          <label htmlFor={`${id}-day`}>{t("Comes")}</label>
          <select id={`${id}-day`} value={summary.weekly ? "week" : "day"} onChange={(e) => act.mutate({ summary: { ...summary, weekly: e.target.value === "week" } })}>
            <option value="day">{t("Every day")}</option>
            <option value="week">{t("Every Monday")}</option>
          </select>
        </div>
        <div className="field">
          <label htmlFor={`${id}-hour`}>{t("Sent at")}</label>
          <select id={`${id}-hour`} value={summary.hour} onChange={(e) => act.mutate({ summary: { ...summary, hour: Number(e.target.value) } })}>
            {Array.from({ length: 24 }, (_, h) => (
              <option key={h} value={h}>
                {hour(h)}
              </option>
            ))}
          </select>
        </div>
        <div className="field">
          <label htmlFor={`${id}-zone`}>{t("Time zone")}</label>
          <select id={`${id}-zone`} value={summary.zone} onChange={(e) => act.mutate({ summary: { ...summary, zone: e.target.value } })}>
            {zones.map((z) => (
              <option key={z} value={z}>
                {z.replaceAll("_", " ")}
              </option>
            ))}
          </select>
        </div>
      </div>
      <div className="check">
        <input id={`${id}-away`} type="checkbox" checked={summary.away ?? false} disabled={act.isPending} onChange={(e) => act.mutate({ summary: { ...summary, away: e.target.checked } })} />
        <label htmlFor={`${id}-away`}>{t("Begin with what happened without me")}</label>
        <p className="hint">
          {t("What was decided, merged, deployed, flagged and spent since the summary before, and how my goals moved.")} <Link to="/home/away">{t("See it now")}</Link>
        </p>
      </div>
      {next && <p className="muted small">{t("The next one goes out on {time}.", { time: fullTime(next) })}</p>}
      <RefusalText error={act.error} />
    </Section>
  );
}

function TakingPart(p: { settings: InboxSettings }) {
  const act = useAct("inbox.choose");
  const id = useId();
  return (
    <Section title={t("Following")}>
      <div className="check">
        <input id={id} type="checkbox" checked={p.settings.follow_by_taking_part} disabled={act.isPending} onChange={(e) => act.mutate({ follow_by_taking_part: e.target.checked })} />
        <label htmlFor={id}>{t("Follow what I take part in")}</label>
        <p className="hint">{t("Whatever you create, change, review or are asked for is followed from then on.")}</p>
      </div>
      <RefusalText error={act.error} />
    </Section>
  );
}

export function Settings() {
  const read = useRead("inbox.settings", {});
  return (
    <Loaded read={read}>
      {(settings) => (
        <div className="inbox-settings">
          <p>{t("Requests from people and decisions reach you soonest. What agents and Plumbline do waits for the summary unless you choose otherwise.")}</p>
          <Browser />
          <Table settings={settings} />
          <Devices />
          <Daily settings={settings} />
          <StandIn />
          <TakingPart settings={settings} />
        </div>
      )}
    </Loaded>
  );
}
