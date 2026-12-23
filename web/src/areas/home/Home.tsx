// What needs someone now, whoever is held up first (NAV-2). The server decides the order. Rows
// under one heading hold up the same: people, agents, other work, or nobody.
import { Bot, CircleHelp } from "lucide-react";
import { type ReactNode, useEffect } from "react";
import { Link, Navigate } from "react-router";
import { useRead, useStart } from "../../api/client";
import type { AgentNow, LandedThing, LandedWhy, Need, NeedAction, OpName, Ops } from "../../api/ops.gen";
import { fromServer, plural, t } from "../../text";
import { Act, Day, Loaded, Notice, Page, Rows, Said, Section, StatusMark, Tag, Time, Who, useKind, useMembers } from "../../ui";
import "./home.css";

const headings = () => ({
  people: t("People wait for you"),
  agents: t("Agents wait for you"),
  work: t("Other work waits for this"),
  nobody: t("Yours, and holding nobody up"),
});
type Now = Ops["home.show"]["output"];
type Held = keyof ReturnType<typeof headings>;

function Title(p: { about: string; title: string | null | undefined }) {
  const { kind, id } = useKind(p.about);
  const title = (
    <span className="name" dir="auto">
      {p.title ?? id}
    </span>
  );
  return kind ? (
    <Link className="row-main" to={kind.to(id)}>
      {title}
    </Link>
  ) : (
    <span className="row-main">{title}</span>
  );
}
function Line(p: { about: string; title: string | null | undefined; what: string; more?: ReactNode; end?: ReactNode; since: number; actions?: ReactNode; under?: ReactNode }) {
  const { kind } = useKind(p.about);
  const Icon = kind?.icon ?? CircleHelp;
  return (
    <li className="row home-row">
      <Icon aria-label={kind?.name} className="home-kind" />
      <div className="home-main">
        <Title about={p.about} title={p.title} />
        <p className="home-what">
          <span dir="auto">{fromServer(p.what)}</span>
          {p.more}
        </p>
        {p.under}
      </div>
      <span className="row-end">
        {p.end}
        <span className="meta">
          <Time at={p.since} />
        </span>
        {p.actions && <span className="row-actions">{p.actions}</span>}
      </span>
    </li>
  );
}

/** What settles something, right in its line. What has to be looked at first is opened instead. */
function Actions(p: { need: Need }) {
  const { about, actions, kind, title } = p.need;
  const { kind: is, id } = useKind(about);
  const of = title ?? id;
  if (kind === "review" && is)
    return (
      <Link className="button" to={is.to(id)}>
        {t("Review")} <bdi className="unseen">{of}</bdi>
      </Link>
    );
  // The server says which operation it is, and has checked that it takes this.
  return actions.map((a: NeedAction) => (
    <Act key={`${a.op} ${a.label ?? ""}`} op={a.op as OpName} input={a.input as Ops[OpName]["input"]} of={of} {...(a.label ? { label: a.label } : {})} />
  ));
}

/** The options of a decision, each with what happens then. The answer counts at once, as in Talk. */
function Options(p: { need: Need }) {
  return (
    <ul className="home-options">
      {p.need.actions.map((a: NeedAction) => (
        <li key={JSON.stringify(a.input)}>
          <Act op={a.op as OpName} input={a.input as Ops[OpName]["input"]} label={a.label ?? ""} of={p.need.title ?? ""} primary={a.recommended === true} />
          <span className="muted small">
            {a.recommended && <>{t("Recommended")}. </>}
            <bdi>{a.then}</bdi>
          </span>
        </li>
      ))}
    </ul>
  );
}

const SHOWN = 3;
function NeedRow(p: { need: Need }) {
  const { need } = p;
  const more = need.holds_up.length - SHOWN;
  const page = useKind(need.about).kind;
  const chooses = need.kind === "decision" && need.actions.length > 0;
  return (
    <Line
      about={need.about}
      title={need.title}
      what={need.what}
      since={need.since}
      actions={!chooses && ((need.kind === "review" && page) || need.actions.length > 0) && <Actions need={need} />}
      under={
        <>
          {need.said && (
            <blockquote className="home-said">
              <Said text={need.said} />
            </blockquote>
          )}
          {chooses && <Options need={need} />}
        </>
      }
      more={
        <>
          {need.holds_up.slice(0, SHOWN).map((m) => (
            <Who key={m} id={m} />
          ))}
          {more > 0 && <span>{plural(more, { one: "and {n} more", other: "and {n} more" })}</span>}
          {need.work > 0 && <span>{plural(need.work, { one: "{n} ticket waits for it", other: "{n} tickets wait for it" })}</span>}
        </>
      }
      end={
        <>
          {need.urgent && (
            <StatusMark mark="warn" tone="bad">
              {t("Urgent")}
            </StatusMark>
          )}
          {need.due && (
            <Tag>
              {t("Due")} <Day day={need.due} />
            </Tag>
          )}
        </>
      }
    />
  );
}

function Needs(p: { home: Now }) {
  const members = useMembers();
  const { needs, more } = p.home;
  const held = (n: Need): Held => {
    if (n.holds_up.some((m) => members.get(m)?.kind !== "agent")) return "people";
    if (n.holds_up.length) return "agents";
    return n.work > 0 ? "work" : "nobody";
  };
  const all = headings();
  return (
    <>
      {(Object.keys(all) as Held[]).map((h) => {
        const rows = needs.filter((n) => held(n) === h);
        return (
          rows.length > 0 && (
            <Section key={h} title={all[h]}>
              <Rows label={all[h]}>
                {rows.map((n) => (
                  <NeedRow key={`${n.about} ${n.kind}`} need={n} />
                ))}
              </Rows>
            </Section>
          )
        );
      })}
      {more > 0 && <p className="muted">{plural(more, { one: "{n} more needs you after these.", other: "{n} more need you after these." })}</p>}
    </>
  );
}

function Agent(p: { now: AgentNow }) {
  return (
    <li className="home-agent">
      <h3>
        <Who id={p.now.agent} />
        {p.now.work.length === 0 && <span className="muted small">{t("Doing nothing right now")}</span>}
      </h3>
      {p.now.work.length > 0 && (
        <Rows label={t("What it is doing")}>
          {p.now.work.map((w) => (
            <Line
              key={w.about}
              about={w.about}
              title={w.title}
              what={w.what}
              since={w.since}
              end={
                w.stuck && (
                  <StatusMark mark="paused" tone="wait">
                    {t("Stuck")}
                  </StatusMark>
                )
              }
            />
          ))}
        </Rows>
      )}
    </li>
  );
}

const whys = (): Record<LandedWhy, string> => ({ yours: t("Your work"), your_agent: t("Your agent's work"), followed: t("You follow it") });
function Landed(p: { home: Now }) {
  const why = whys();
  return (
    <Section title={t("Landed since your last visit")}>
      <Rows label={t("Landed since your last visit")}>
        {p.home.landed.map((l: LandedThing) => (
          <Line key={l.about} about={l.about} title={l.title} what={why[l.why]} since={l.at} more={l.why !== "yours" && <Who id={l.by} />} />
        ))}
      </Rows>
      {p.home.more_landed && (
        <p className="muted">
          {t("There may be more.")} <Link to="/activity">{t("See everything that happened")}</Link>
        </p>
      )}
    </Section>
  );
}

/** Says that someone is looking, for as long as they do. What landed is counted from the last time. */
function useVisit() {
  const start = useStart();
  useEffect(() => {
    // Without this it only takes longer until something is not new any more.
    const look = () => document.visibilityState === "visible" && void start("home.look", {}).catch(() => undefined);
    look();
    const timer = setInterval(look, 10 * 60_000);
    document.addEventListener("visibilitychange", look);
    return () => {
      clearInterval(timer);
      document.removeEventListener("visibilitychange", look);
    };
    // Once for each time this is opened.
  }, []);
}

export function Home() {
  const read = useRead("home.show", {});
  useVisit();
  const teams = useRead("access.teams", {});
  // Nothing was set up yet, and that starts with a team.
  if (teams.data?.items.length === 0) return <Navigate to="/tickets" replace />;
  return (
    <Page title={t("Now")}>
      <Loaded read={read}>
        {(home) => (
          <div className="home">
            {home.needs.length > 0 ? (
              <Needs home={home} />
            ) : (
              <Notice title={t("Nobody waits for you")}>
                <p>
                  {t("Decisions, reviews and tickets that need you appear here, whoever is held up first.")} <Link to="/tickets">{t("Find something to work on")}</Link>
                </p>
              </Notice>
            )}
            {home.landed.length > 0 && <Landed home={home} />}
            {home.agents.length > 0 && (
              <Section title={t("Your agents")} actions={<Bot aria-hidden="true" className="home-kind" />}>
                <ul className="home-agents">
                  {home.agents.map((a) => (
                    <Agent key={a.agent} now={a} />
                  ))}
                </ul>
              </Section>
            )}
          </div>
        )}
      </Loaded>
    </Page>
  );
}
