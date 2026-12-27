// What became of the work of a workflow or an agent, week by week (FAC-22).
import { useRead } from "../../api/client";
import type { Became, Quality as Counted } from "../../api/ops.gen";
import { duration, number, plural, shortDate, t } from "../../text";
import { Loaded, type Mark, Reference, Section, StatusMark, type Tone, usePrefs } from "../../ui";
import { dollars } from "./parts";

const became: Record<Became, [string, Mark, Tone | undefined]> = {
  merged: [t("Merged"), "done", "good"],
  reverted: [t("Taken back"), "warn", "bad"],
  abandoned: [t("Closed without merging"), "crossed", undefined],
  open: [t("Not decided yet"), "empty", undefined],
};
const parts = ["merged", "open", "abandoned", "reverted"] as const;
const all = (q: Counted) => q.merged + q.open + q.abandoned + q.reverted;

function Weeks(p: { weeks: { until: number; quality: Counted }[] }) {
  const most = Math.max(1, ...p.weeks.map((w) => all(w.quality)));
  return (
    <figure className="outcomes">
      <ol>
        {p.weeks.map((w) => {
          const q = w.quality;
          const said = t("Week to {day}: {merged} merged, {reverted} taken back, {abandoned} closed without merging, {open} not decided, {cost}", { day: shortDate(w.until), merged: q.merged, reverted: q.reverted, abandoned: q.abandoned, open: q.open, cost: dollars(q.cost) });
          return (
            <li key={w.until} title={said}>
              <span className="unseen">{said}</span>
              {parts.map((of) => q[of] > 0 && <span key={of} aria-hidden="true" data-of={of} style={{ blockSize: `${(q[of] / most) * 100}%` }} />)}
            </li>
          );
        })}
      </ol>
      <figcaption className="small muted">
        {parts.map((of) => (
          <span key={of} data-of={of}>
            {became[of][0]}
          </span>
        ))}
      </figcaption>
    </figure>
  );
}

/** Of an agent, `inside` the part of its page that lists the work itself. */
export function Quality(p: ({ workflow: string } | { agent: string }) & { inside?: boolean }) {
  const { inside, ...of } = p;
  const read = useRead("agents.quality", of);
  const { full } = usePrefs();
  const numbers = <Numbers read={read} />;
  if (!inside) return <Section title={t("What came of its work")}>{numbers}</Section>;
  // Nobody opens a table of nothing.
  if (!read.data || (all(read.data.total) === 0 && !full)) return null;
  return (
    <details open={full}>
      <summary>{t("In numbers, week by week")}</summary>
      {numbers}
    </details>
  );
}
function Numbers(p: { read: ReturnType<typeof useRead<"agents.quality">> }) {
  const { read } = p;
  return (
      <Loaded read={read} empty={(x) => all(x.total) === 0 && <p className="muted">{t("It has made no changes to code in the last 12 weeks. Once it does, this shows how many were merged, and what one cost.")}</p>}>
        {(x) => {
          const numbers: [string, string][] = [
            [t("Merged"), number(x.total.merged)],
            [t("Taken back"), number(x.total.reverted)],
            [t("Closed without merging"), number(x.total.abandoned)],
            [t("Sent back by a reviewer"), number(x.total.sent_back)],
            [t("Time people spent, about"), duration(x.total.human)],
            [t("Cost of a merged change"), x.cost_of_merged == null ? t("none yet") : dollars(x.cost_of_merged)],
          ];
          return (
            <>
              <dl className="numbers">
                {numbers.map(([name, value]) => (
                  <div key={name}>
                    <dt>{name}</dt>
                    <dd className="tabular">{value}</dd>
                  </div>
                ))}
              </dl>
              <Weeks weeks={x.weeks} />
              {x.versions.length > 1 && (
                <div className="table-room" tabIndex={0} role="region" aria-label={t("By version")}>
                  <table className="models">
                    <thead>
                      <tr>
                        {[t("Version"), t("Changes"), t("Merged"), t("Taken back"), t("Time people spent, about"), t("Cost")].map((h) => (
                          <th key={h} scope="col">
                            {h}
                          </th>
                        ))}
                      </tr>
                    </thead>
                    <tbody>
                      {x.versions.map((v) => (
                        <tr key={v.version} className="tabular">
                          <th scope="row">{number(v.version)}</th>
                          <td>{number(all(v.quality))}</td>
                          <td>{number(v.quality.merged)}</td>
                          <td>{number(v.quality.reverted)}</td>
                          <td>{duration(v.quality.human)}</td>
                          <td>{dollars(v.quality.cost)}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
              <details>
                <summary>{t("The latest changes")}</summary>
                <ul className="latest">
                  {x.changes.map((c) => {
                    const [name, mark, tone] = became[c.became];
                    return (
                      <li key={c.subject}>
                        <Reference subject={c.subject} />{" "}
                        <StatusMark mark={mark} {...(tone && { tone })}>
                          {name}
                        </StatusMark>
                        {c.sent_back > 0 && <span className="small muted"> {plural(c.sent_back, { one: "sent back once", other: "sent back {n} times" })}</span>}
                      </li>
                    );
                  })}
                </ul>
              </details>
              <p className="small muted">{t("The last 12 weeks, by the week in which the work began. The time counts what people did on the changes. Reading without doing anything is not seen.")}</p>
              {x.cut && <p className="small muted">{t("There was more than could be counted, so the numbers are too low.")}</p>}
            </>
          );
        }}
      </Loaded>
  );
}
