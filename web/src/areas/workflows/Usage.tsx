// What runs took, what they cost, and what would make that less (CI-18).
import { Lightbulb } from "lucide-react";
import { type ReactNode, useState } from "react";
import { Link } from "react-router";
import { useRead } from "../../api/client";
import type { CostOf, Ops, UsageOf, UsageOfDay, UsageSum } from "../../api/ops.gen";
import { dayAt, fromServer, number, plural, shortDate, t } from "../../text";
import { Loaded, Notice, Reference, Section, Time, Who } from "../../ui";
import { AllThatCostMore } from "../agents/Jump";
import { Lasted, PlaceName, dollars, size, useWhere } from "./common";
import { Money } from "./Run";

const rate = (s: UsageSum): string => {
  const ended = s.succeeded + s.failed;
  return ended ? number(s.succeeded / ended, { style: "percent" }) : t("None yet");
};
const DAY = 86_400_000;

/** What each day cost, or its runs, with those that failed at the foot, where they are easiest to compare. */
function Days(p: { days: UsageOfDay[]; span: number }) {
  const [at, setAt] = useState<number>();
  const cost = p.days.some((d) => d.sum.cost > 0);
  const [chosen, setChosen] = useState<"cost" | "runs">();
  const what = chosen ?? (cost ? "cost" : "runs");
  const today = Math.floor(Date.now() / DAY) * DAY;
  const known = new Map(p.days.map((d) => [d.at, d.sum]));
  const all = Array.from({ length: p.span }, (_, i) => today - (p.span - 1 - i) * DAY);
  const most = Math.max(1, ...p.days.map((d) => d.sum[what]));
  const shown = at === undefined ? undefined : known.get(at);
  // The days are UTC days, so noon is on the same date nearly everywhere.
  const date = (d: number) => shortDate(d + DAY / 2);
  return (
    <figure className="workflows-days">
      <figcaption>
        <span className="small muted">
          {at === undefined
            ? what === "cost"
              ? t("What each day cost, {amount} at most", { amount: dollars(most) })
              : plural(most, { one: "Runs on each day, {n} at most", other: "Runs on each day, {n} at most" })
            : `${date(at)}: ${plural(shown?.runs ?? 0, { one: "{n} run", other: "{n} runs" })}, ${t("{n} failed", { n: shown?.failed ?? 0 })}, ${dollars(shown?.cost ?? 0)}`}
        </span>
        {what === "runs" && (
          <span className="workflows-legend small">
            <span>
              <i data-tone="bad" />
              {t("Failed")}
            </span>
            <span>
              <i />
              {t("Others")}
            </span>
          </span>
        )}
        {cost && (
          <fieldset className="workflows-choice">
            <legend className="unseen">{t("What the bars show")}</legend>
            {(["cost", "runs"] as const).map((x) => (
              <button key={x} type="button" aria-pressed={x === what} onClick={() => setChosen(x)}>
                {x === "cost" ? t("Cost") : t("Runs")}
              </button>
            ))}
          </fieldset>
        )}
      </figcaption>
      <div className="day-bars" aria-hidden="true" onPointerLeave={() => setAt(undefined)}>
        {all.map((d) => {
          const s = known.get(d);
          return (
            <div key={d} data-at={d === at} onPointerEnter={() => setAt(d)}>
              {s && <i style={{ blockSize: `${(100 * (what === "cost" ? s.cost : s.runs - s.failed)) / most}%` }} />}
              {s && what === "runs" && s.failed > 0 && <i data-tone="bad" style={{ blockSize: `${(100 * s.failed) / most}%` }} />}
            </div>
          );
        })}
      </div>
      <div className="day-ends small muted" aria-hidden="true">
        <time dateTime={dayAt((all[0] ?? today) + DAY / 2)}>{date(all[0] ?? today)}</time>
        <span>{t("Today")}</span>
      </div>
    </figure>
  );
}

function Table(p: { title: string; folded?: boolean; rows: UsageOf[]; name: (u: UsageOf) => ReactNode }) {
  if (p.rows.length === 0) return null;
  return (
    <Section title={p.title} {...(p.folded ? { folded: true, note: number(p.rows.length) } : {})}>
      <div className="table-scroll" role="region" aria-label={p.title} tabIndex={0}>
        <table className="usage">
          <thead>
            <tr>
              <th scope="col">{t("Name")}</th>
              <th scope="col">{t("Runs")}</th>
              <th scope="col">{t("Succeeded")}</th>
              <th scope="col">{t("Worked")}</th>
              <th scope="col">{t("Waited")}</th>
              <th scope="col">{t("Cost")}</th>
            </tr>
          </thead>
          <tbody>
            {p.rows.map((u) => (
              <tr key={u.id}>
                <th scope="row">{p.name(u)}</th>
                <td>{number(u.sum.runs)}</td>
                <td>{rate(u.sum)}</td>
                <td>{<Lasted ms={u.sum.worked} />}</td>
                <td>{<Lasted ms={u.sum.waited} />}</td>
                <td>{dollars(u.sum.cost)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </Section>
  );
}

/** Who or what the money went to. The bar compares each with the first, which cost most. */
function Costs(p: { title: string; rows: CostOf[]; name: (c: CostOf) => ReactNode }) {
  const most = Math.max(1, ...p.rows.map((c) => c.cost.models + c.cost.machines));
  // The one that cost most answers the question of most people who come here.
  const [first] = p.rows;
  if (!first) return null;
  return (
    <Section title={p.title} folded note={<>{first.id ? p.name(first) : t("None in particular")} {dollars(first.cost.models + first.cost.machines)}</>}>
      <div className="table-scroll" role="region" aria-label={p.title} tabIndex={0}>
        <table className="usage">
          <thead>
            <tr>
              <th scope="col">{t("Name")}</th>
              <th scope="col">{t("Models")}</th>
              <th scope="col">{t("Machines")}</th>
              <th scope="col">{t("Cost")}</th>
            </tr>
          </thead>
          <tbody>
            {p.rows.map((c) => {
              const all = c.cost.models + c.cost.machines;
              return (
                <tr key={c.id}>
                  <th scope="row">
                    {c.id ? p.name(c) : <span className="muted">{t("None in particular")}</span>}
                    <span className="cost-share" aria-hidden="true" style={{ inlineSize: `${(100 * all) / most}%` }} />
                  </th>
                  <td>{dollars(c.cost.models)}</td>
                  <td>{dollars(c.cost.machines)}</td>
                  <td>{dollars(all)}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </Section>
  );
}

/** What the money was for, beside what came of it. */
function ByGoal(p: { days: number; place: string | undefined }) {
  const rows = useRead("usage.costs", { days: p.days, ...(p.place ? { place: p.place } : {}) }).data?.goals ?? [];
  if (rows.length === 0) return null;
  const title = t("By goal");
  return (
    <Section title={title} about={t("What runs cost while they worked on tickets of a goal, or on changes for them. What was spent before Plumbline counted this is not in it.")}>
      <div className="table-scroll" role="region" aria-label={title} tabIndex={0}>
        <table className="usage">
          <thead>
            <tr>
              <th scope="col">{t("Name")}</th>
              <th scope="col">{t("Tickets done")}</th>
              <th scope="col">{t("Cost")}</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((g) => (
              <tr key={g.id}>
                <th scope="row">{g.name ? <Link to={`/plans/p/${g.id.slice(g.id.indexOf(":") + 1)}`}><bdi>{g.name}</bdi></Link> : <span className="muted">{t("A goal that you cannot see")}</span>}</th>
                <td>{g.name ? number(g.done) : ""}</td>
                <td>{dollars(g.cost.models + g.cost.machines)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </Section>
  );
}

function Stored(p: { of: Ops["usage.costs"]["output"]["storage"] }) {
  if (p.of.at == null) return null;
  return (
    <Section title={t("Stored")} folded note={size(p.of.places.reduce((n, s) => n + s.used.bytes, 0))}>
      <div className="table-scroll" role="region" aria-label={t("Stored")} tabIndex={0}>
        <table className="usage">
          <thead>
            <tr>
              <th scope="col">{t("Name")}</th>
              <th scope="col">{t("Files")}</th>
              <th scope="col">{t("Size")}</th>
            </tr>
          </thead>
          <tbody>
            {p.of.places.map((s) => (
              <tr key={s.id}>
                <th scope="row">{s.id === "org" ? t("Conversations and all else") : <PlaceName scope={s.id} />}</th>
                <td>{number(s.used.files)}</td>
                <td>{size(s.used.bytes)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <p className="muted small">
        {t("Measured once a day.")} <Time at={p.of.at} />
      </p>
    </Section>
  );
}

const none: UsageSum = { cancelled: 0, runs: 0, succeeded: 0, failed: 0, worked: 0, waited: 0, cost: 0 };
/** What each place took and what it cost, in one list. Some of it costs without a run, such as a workbench. */
function withCosts(places: UsageOf[], costs: CostOf[]): UsageOf[] {
  const sums = new Map(places.map((x) => [x.id, x]));
  for (const c of costs) {
    const x = sums.get(c.id) ?? { id: c.id, name: c.name, sum: none };
    sums.set(c.id, { ...x, sum: { ...x.sum, cost: Math.max(x.sum.cost, c.cost.models + c.cost.machines) } });
  }
  return [...sums.values()].sort((a, b) => b.sum.cost - a.sum.cost);
}

/** Most agents can work in programs elsewhere, and then a small sum here says nothing about them. */
function NotCounted() {
  const agents = useRead("fleet.roster", {}).data?.agents ?? [];
  const unknown = agents.filter((a) => a.cost == null).length;
  return (
    <p className="muted">
      {unknown > 0 && <>{plural(unknown, { one: "{n} agent works in a program elsewhere, and what it costs is not known here.", other: "{n} agents work in programs elsewhere, and what they cost is not known here." })} </>}
      <Link to="/agents/all?by=team">{t("What came of the work of all agents")}</Link>
    </p>
  );
}

/** What it costs: who and what the money goes to, how far budgets are used up, and storage (ADM-3). */
function Spending(p: { days: number; place: string | undefined; places: UsageOf[] }) {
  const read = useRead("usage.costs", { days: p.days, ...(p.place ? { place: p.place } : {}) });
  return (
    <Loaded read={read}>
      {(c) => (
        <>
          {c.budgets.length > 0 && (
            <Section title={t("Budgets")}>
              <ul className="budgets" aria-label={t("Budgets")}>
                {c.budgets.map((b) => (
                  <li key={b.id}>
                    <div>
                      <strong>{b.id.startsWith("workflow:") ? <Reference subject={b.id} plain /> : b.id.startsWith("agent:") ? <Who id={b.id.slice(6)} /> : <PlaceName scope={b.id} />}</strong>
                    </div>
                    <Money money={b} />
                  </li>
                ))}
              </ul>
            </Section>
          )}
          <Table title={t("By team and repository")} folded rows={withCosts(p.places, [...c.teams, ...c.repositories])} name={(x) => <PlaceName scope={x.id} />} />
          <Costs title={t("Cost by agent")} rows={c.agents} name={(x) => <Who id={x.id} />} />
          <Costs title={t("Cost by person it was for")} rows={c.people} name={(x) => <Who id={x.id} />} />
          <Stored of={c.storage} />
        </>
      )}
    </Loaded>
  );
}

const spans = [7, 30, 90];
export function Usage() {
  const place = useWhere();
  const [days, setDays] = useState(30);
  const read = useRead("usage.get", { days, ...(place ? { place } : {}) });
  return (
    <Loaded
      read={read}
      empty={(u) =>
        u.all.runs === 0 &&
        days === 30 && (
          <>
            <Notice title={t("Nothing to add up yet")}>
              <p>{t("Once runs have ended, this shows what they cost, how long they took and waited, and how many succeeded.")}</p>
            </Notice>
            <Spending days={days} place={place} places={[]} />
            <NotCounted />
          </>
        )
      }
    >
      {(u) => (
        <>
          <fieldset className="workflows-choice">
            <legend className="unseen">{t("How far back")}</legend>
            {spans.map((n) => (
              <button key={n} type="button" aria-pressed={n === days} onClick={() => setDays(n)}>
                {plural(n, { one: "{n} day", other: "{n} days" })}
              </button>
            ))}
          </fieldset>
          <dl className="sums">
            {(
              [
                [t("Runs"), number(u.all.runs)],
                [t("Succeeded"), rate(u.all)],
                [t("Worked"), <Lasted key="w" ms={u.all.worked} />],
                [t("Waited"), <Lasted key="q" ms={u.all.waited} />],
                [t("Cost"), dollars(u.all.cost)],
              ] as const
            ).map(([name, value]) => (
              <div key={name}>
                <dt>{name}</dt>
                <dd>{value}</dd>
              </div>
            ))}
          </dl>
          <NotCounted />
          <AllThatCostMore />
          <Days days={u.by_day} span={days} />
          {u.suggestions.length > 0 && (
            <Section title={t("What would make it less")}>
              <ul className="workflows-causes">
                {u.suggestions.map((s) => (
                  <li key={s.workflow + s.text}>
                    <strong>
                      <Lightbulb aria-hidden="true" />
                      <Reference subject={`workflow:${s.workflow}`} plain />
                    </strong>
                    <p>{fromServer(s.text)}</p>
                  </li>
                ))}
              </ul>
            </Section>
          )}
          <ByGoal days={days} place={place} />
          <Table title={t("By workflow")} folded rows={u.by_workflow} name={(x) => <Link to={`/workflows/w/${x.id}`}><bdi>{x.name}</bdi></Link>} />
          <Spending days={days} place={place} places={u.by_place} />
          <Table title={t("By day, as a table")} folded rows={[...u.by_day].reverse().map((d) => ({ id: String(d.at), name: "", sum: d.sum }))} name={(x) => <Time at={Number(x.id) + DAY / 2} />} />
        </>
      )}
    </Loaded>
  );
}
