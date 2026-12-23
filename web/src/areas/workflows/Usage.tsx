// What runs took, what they cost, and what would make that less (CI-18).
import { ChartColumn, Lightbulb } from "lucide-react";
import { type ReactNode, useState } from "react";
import { useRead } from "../../api/client";
import type { UsageOf, UsageOfDay, UsageSum } from "../../api/ops.gen";
import { fromServer, number, plural, shortDate, t } from "../../text";
import { Loaded, Notice, Reference, Section, Time } from "../../ui";
import { Lasted, PlaceName, dollars, useWhere } from "./common";

const rate = (s: UsageSum): string => {
  const ended = s.succeeded + s.failed;
  return ended ? number(s.succeeded / ended, { style: "percent" }) : t("None yet");
};
const DAY = 86_400_000;

/** Runs on each day, with those that failed at the foot, where they are easiest to compare. */
function Days(p: { days: UsageOfDay[]; span: number }) {
  const [at, setAt] = useState<number>();
  const today = Math.floor(Date.now() / DAY) * DAY;
  const known = new Map(p.days.map((d) => [d.at, d.sum]));
  const all = Array.from({ length: p.span }, (_, i) => today - (p.span - 1 - i) * DAY);
  const most = Math.max(1, ...p.days.map((d) => d.sum.runs));
  const shown = at === undefined ? undefined : known.get(at);
  // The days are UTC days, so noon is on the same date nearly everywhere.
  const date = (d: number) => shortDate(d + DAY / 2);
  return (
    <figure className="workflows-days">
      <figcaption>
        <span className="small muted">
          {at === undefined
            ? plural(most, { one: "Runs on each day, {n} at most", other: "Runs on each day, {n} at most" })
            : `${date(at)}: ${plural(shown?.runs ?? 0, { one: "{n} run", other: "{n} runs" })}, ${t("{n} failed", { n: shown?.failed ?? 0 })}, ${dollars(shown?.cost ?? 0)}`}
        </span>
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
      </figcaption>
      <div className="day-bars" aria-hidden="true" onPointerLeave={() => setAt(undefined)}>
        {all.map((d) => {
          const s = known.get(d);
          return (
            <div key={d} data-at={d === at} onPointerEnter={() => setAt(d)}>
              {s && <i style={{ blockSize: `${(100 * (s.runs - s.failed)) / most}%` }} />}
              {s && s.failed > 0 && <i data-tone="bad" style={{ blockSize: `${(100 * s.failed) / most}%` }} />}
            </div>
          );
        })}
      </div>
      <div className="day-ends small muted" aria-hidden="true">
        <span>{date(all[0] ?? today)}</span>
        <span>{t("Today")}</span>
      </div>
    </figure>
  );
}

function Table(p: { title: string; rows: UsageOf[]; name: (u: UsageOf) => ReactNode }) {
  return (
    <Section title={p.title}>
      <div className="table-scroll">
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
          <Notice title={t("Nothing to add up yet")} icon={ChartColumn}>
            <p>{t("Once runs have ended, this shows what they cost, how long they took and waited, and how many succeeded.")}</p>
          </Notice>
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
          <Table title={t("By workflow")} rows={u.by_workflow} name={(x) => <Reference subject={`workflow:${x.id}`} plain />} />
          <Table title={t("By place")} rows={u.by_place} name={(x) => <PlaceName scope={x.id} />} />
          {u.by_day.length > 0 && (
            <details>
              <summary>{t("By day, as a table")}</summary>
              <Table title={t("By day")} rows={[...u.by_day].reverse().map((d) => ({ id: String(d.at), name: "", sum: d.sum }))} name={(x) => <Time at={Number(x.id) + DAY / 2} />} />
            </details>
          )}
        </>
      )}
    </Loaded>
  );
}
