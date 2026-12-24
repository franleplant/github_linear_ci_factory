// What a team's past weeks say. Every number opens the tickets behind it (PLAN-14).
import { type ReactNode, useState } from "react";
import { useNavigate, useParams } from "react-router";
import { useAll, useRead } from "../../api/client";
import type { Figure, Ops, Week } from "../../api/ops.gen";
import { duration, number, plural, shortDate, t } from "../../text";
import { Loaded, Menu, Notice, Section, Time } from "../../ui";
import { TicketRows, categories } from "../tickets/state";

type Report = Ops["insights.team"]["output"];
type Open = { name: string; tickets: string[] };
type Ask = (open: Open) => void;

function Behind(p: { open: Open; onClose: () => void }) {
  const read = useRead("tickets.some", { tickets: p.open.tickets });
  return (
    <div className="behind" role="region" aria-label={p.open.name}>
      <header>
        <h3>{p.open.name}</h3>
        <button type="button" className="button quiet" onClick={p.onClose}>
          {t("Close")}
        </button>
      </header>
      <Loaded read={read}>{(all) => <TicketRows label={p.open.name} tickets={all} />}</Loaded>
    </div>
  );
}
/** A part of the report, with room for the tickets behind one of its numbers. */
function Part(p: { title: string; about?: string; children: (ask: Ask, open: Open | null) => ReactNode }) {
  const [open, setOpen] = useState<Open | null>(null);
  return (
    <Section title={p.title}>
      {p.about && <p className="muted">{p.about}</p>}
      {p.children((next) => setOpen(open?.name === next.name ? null : next), open)}
      {open && <Behind key={open.name} open={open} onClose={() => setOpen(null)} />}
    </Section>
  );
}

// Weeks begin at midnight in UTC, so noon is on the same date nearly everywhere.
const weekOf = (w: Week): string => shortDate(w.from + 43_200_000);

/** One bar for each week. With two parts, the second is hatched, and the legend says what each is. */
function Weeks(p: { weeks: Week[]; name: string; parts: { name: string; of: (w: Week) => Figure }[]; open: Open | null; onOpen: Ask }) {
  const { parts } = p;
  const total = (w: Week): number => parts.reduce((n, x) => n + x.of(w).value, 0);
  const highest = Math.max(0, ...p.weeks.map(total));
  const most = Math.max(1, highest);
  return (
    <figure className="weeks">
      <figcaption>
        <strong>{p.name}</strong>
        {parts.length > 1 && (
          <span className="legend">
            {parts.map((x, i) => (
              <span key={x.name}>
                <i data-part={i} aria-hidden="true" /> {x.name}
              </span>
            ))}
          </span>
        )}
        <span className="muted small tabular">{t("Most in a week: {n}", { n: number(highest) })}</span>
      </figcaption>
      <div className="week-bars">
        {p.weeks.map((w) => {
          const each = parts.map((x) => ({ name: x.name, ...x.of(w) }));
          const said = parts.length > 1 ? each.map((x) => `${x.name} ${number(x.value)}`).join(", ") : number(total(w));
          const name = t("{what}, week from {day}: {n}", { what: p.name, day: weekOf(w), n: said });
          return (
            <button key={w.from} type="button" title={name} aria-label={name} aria-expanded={p.open?.name === name} disabled={total(w) === 0} onClick={() => p.onOpen({ name, tickets: each.flatMap((x) => x.tickets) })}>
              <span className="week-value tabular" aria-hidden="true">{total(w) > 0 && number(total(w))}</span>
              <span className="week-bar" aria-hidden="true">
                {each.toReversed().map((x, i) => x.value > 0 && <i key={x.name} data-part={each.length - 1 - i} style={{ blockSize: `${(x.value / most) * 100}%` }} />)}
              </span>
            </button>
          );
        })}
      </div>
      <p className="week-days muted small" aria-hidden="true">
        <time>{p.weeks[0] && weekOf(p.weeks[0])}</time>
        <span>{t("now")}</span>
      </p>
    </figure>
  );
}

/** A length against the longest of its kind. The whole line opens what it counts. */
function Line(p: { name: ReactNode; value: string; share: number; label: string; open: Open | null; tickets: string[]; onOpen: Ask }) {
  return (
    <li>
      <button type="button" aria-expanded={p.open?.name === p.label} disabled={p.tickets.length === 0} onClick={() => p.onOpen({ name: p.label, tickets: p.tickets })}>
        <span>{p.name}</span>
        <span className="line-bar" aria-hidden="true">
          <i style={{ inlineSize: `${p.share}%` }} />
        </span>
        <span className="tabular">{p.value}</span>
      </button>
    </li>
  );
}

const ages = [t("Less than a week"), t("1 to 4 weeks"), t("4 weeks to 3 months"), t("More than 3 months")];

function Scope(p: { scope: NonNullable<Report["scope"]> }) {
  const s = p.scope;
  const parts: [string, Figure][] = [
    [t("Added"), s.added],
    [t("Estimated higher"), s.grew],
    [t("Taken out"), s.removed],
    [t("Estimated lower"), s.shrank],
  ];
  const most = Math.max(1, ...parts.map(([, f]) => f.value));
  return (
    <Part title={t("How the plan changed")} about={t("It began with {before} and holds {now}, in estimates.", { before: number(s.before), now: number(s.now) })}>
      {(ask, open) => (
        <>
          <p className="muted small">
            {t("Counted since")} <Time at={s.since} />
          </p>
          <ul className="lines-of">
            {parts.map(([name, f]) => (
              <Line key={name} name={name} label={name} value={number(f.value)} share={(100 * f.value) / most} tickets={f.tickets} open={open} onOpen={ask} />
            ))}
          </ul>
        </>
      )}
    </Part>
  );
}

function Shown(p: { report: Report }) {
  const { weeks, stays, scope } = p.report;
  const open = p.report.ages;
  const slowest = Math.max(1, ...stays.map((s) => s.slow));
  const oldest = Math.max(1, ...open.map((a) => a.open.value));
  if (weeks.every((w) => w.created.value + w.finished.value + w.reopened.value === 0) && open.every((a) => a.open.value === 0))
    return (
      <Notice title={t("Nothing to report yet")}>
        <p>{t("Once tickets are added and finished, this shows how the work goes, week by week.")}</p>
      </Notice>
    );
  return (
    <div className="insights">
      <Part title={t("Pace")} about={t("Press a bar to see the tickets it counts.")}>
        {(ask, now) => (
          <div className="week-figures">
            <Weeks weeks={weeks} name={t("Finished")} parts={[{ name: t("People"), of: (w) => w.by_people }, { name: t("Agents"), of: (w) => w.by_agents }]} open={now} onOpen={ask} />
            <Weeks weeks={weeks} name={t("Work finished, in estimates")} parts={[{ name: t("Work"), of: (w) => w.work }]} open={now} onOpen={ask} />
            <Weeks weeks={weeks} name={t("Added")} parts={[{ name: t("Added"), of: (w) => w.created }]} open={now} onOpen={ask} />
            <Weeks weeks={weeks} name={t("Opened again")} parts={[{ name: t("Opened again"), of: (w) => w.reopened }]} open={now} onOpen={ask} />
          </div>
        )}
      </Part>
      {scope && <Scope scope={scope} />}
      {stays.length > 0 && (
        <Part title={t("Time in each status")} about={t("Of tickets finished in these weeks. Half took less than the first time, and one in ten took longer than the second.")}>
          {(ask, now) => (
            <ul className="lines-of">
              {stays.map((s) => (
                <Line
                  key={s.category}
                  name={categories[s.category].name}
                  label={t("Finished tickets by their time in {status}", { status: categories[s.category].name })}
                  value={t("{usual}, {slow}", { usual: duration(s.usual * 60_000), slow: duration(s.slow * 60_000) })}
                  share={(100 * s.usual) / slowest}
                  tickets={s.tickets}
                  open={now}
                  onOpen={ask}
                />
              ))}
            </ul>
          )}
        </Part>
      )}
      <Part title={t("Age of open tickets")}>
        {(ask, now) => (
          <ul className="lines-of">
            {open.map((a, i) => (
              <Line key={a.days} name={ages[i]} label={t("Open for: {age}", { age: ages[i] ?? "" })} value={number(a.open.value)} share={(100 * a.open.value) / oldest} tickets={a.open.tickets} open={now} onOpen={ask} />
            ))}
          </ul>
        )}
      </Part>
    </div>
  );
}

const spans = [4, 12, 26, 52];

export function Insights(p: { team: string }) {
  const { of } = useParams();
  const go = useNavigate();
  const [weeks, setWeeks] = useState(12);
  const projects = useAll("projects.list", { team: p.team }).data?.items.map((s) => s.project) ?? [];
  const project = projects.find((x) => x.id === of);
  const read = useRead("insights.team", { team: p.team, weeks, project: of ?? null });
  const to = (id?: string) => void go(`/plans/insights/${p.team}${id ? `/${id}` : ""}`);
  return (
    <>
      <div className="look-bar">
        <Menu label={t("How far back")} button={plural(weeks, { one: "1 week", other: "{n} weeks" })} choices={spans.map((n) => ({ name: plural(n, { one: "1 week", other: "{n} weeks" }), chosen: n === weeks, run: () => setWeeks(n) }))} />
        {projects.length > 0 && (
          <Menu label={t("Which work")} button={project ? <bdi>{project.name}</bdi> : t("All work")} choices={[{ name: t("All work"), chosen: !of, run: () => to() }, ...projects.map((x) => ({ name: x.name, chosen: x.id === of, run: () => to(x.id) }))]} />
        )}
      </div>
      <Loaded read={read}>{(r) => <Shown report={r} />}</Loaded>
    </>
  );
}
