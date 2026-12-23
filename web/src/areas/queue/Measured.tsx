import { useState } from "react";
import { useRead } from "../../api/client";
import { number, plural, rich, shortDate, t } from "../../text";
import { Lasting, Loaded, Menu, Notice, Section } from "../../ui";
import { type QueueNow, causes, money } from "./state";

const spans = [7, 14, 30, 90];

export function Measured(p: { queue: QueueNow }) {
  const [days, setDays] = useState(14);
  const read = useRead("queue.measures", { repo: p.queue.repo, branch: p.queue.branch, days });
  const span = (n: number) => plural(n, { one: "Last day", other: "Last {n} days" });
  return (
    <>
      <div>
        <Menu label={t("Over what time")} button={span(days)} choices={spans.map((n) => ({ name: span(n), chosen: n === days, run: () => setDays(n) }))} />
      </div>
      <Loaded read={read}>
        {({ all, days: each, causes: why, unreliable }) => {
          if (all.merged + all.removed + all.tests === 0)
            return (
              <Notice title={t("Nothing to measure yet")}>
                <p>{t("Once pull requests go through the queue, this shows how long they take, what fails and what it costs.")}</p>
              </Notice>
            );
          const most = Math.max(1, ...each.map((d) => d.merged + d.removed));
          const first = each[0];
          const last = each[each.length - 1];
          return (
            <>
              <dl className="queue-tiles">
                <div>
                  <dt>{t("Merged")}</dt>
                  <dd>{number(all.merged)}</dd>
                </div>
                <div>
                  <dt>{t("Usual time from queued to merged")}</dt>
                  <dd>
                    {all.usual_time == null ? "–" : <Lasting ms={all.usual_time} />}
                    {all.long_time != null && <div className="small">{rich("Nine of ten within {time}", { time: <Lasting key="t" ms={all.long_time} /> })}</div>}
                  </dd>
                </div>
                <div>
                  <dt>{t("Tests that failed")}</dt>
                  <dd>
                    {all.tests ? number(all.failed / all.tests, { style: "percent", maximumFractionDigits: 0 }) : "–"}
                    <div className="small">{t("{failed} of {tests}", { failed: all.failed, tests: all.tests })}</div>
                  </dd>
                </div>
                <div>
                  <dt>{t("Tested again")}</dt>
                  <dd>
                    {number(all.retests)}
                    <div className="small">{t("because something ahead changed")}</div>
                  </dd>
                </div>
                <div>
                  <dt>{t("Cost")}</dt>
                  <dd>
                    {money(all.cost)}
                    {all.merged > 0 && <div className="small">{t("{cost} for each that merged", { cost: money(all.cost / all.merged) })}</div>}
                  </dd>
                </div>
              </dl>
              <Section title={t("Each day")}>
                <div className="queue-legend">
                  <span>
                    <i className="queue-merged" />
                    {t("Merged")}
                  </span>
                  <span>
                    <i className="queue-left" />
                    {t("Left without merging")}
                  </span>
                </div>
                <div className="queue-days" aria-hidden="true" style={{ "--most": most } as React.CSSProperties}>
                  {each.map((d) => (
                    <div key={d.day} title={t("{day}: {merged} merged, {removed} left", { day: shortDate(d.day), merged: d.merged, removed: d.removed })}>
                      {d.merged > 0 && <i className="queue-merged" style={{ "--n": d.merged } as React.CSSProperties} />}
                      {d.removed > 0 && <i className="queue-left" style={{ "--n": d.removed } as React.CSSProperties} />}
                    </div>
                  ))}
                </div>
                <div className="queue-ends" aria-hidden="true">
                  <time>{first && shortDate(first.day)}</time>
                  <time>{last && shortDate(last.day)}</time>
                </div>
                <details>
                  <summary>{t("As a table")}</summary>
                  <div className="queue-table" tabIndex={0} role="region" aria-label={t("Each day")}>
                    <table>
                      <thead>
                        <tr>
                          {[t("Day"), t("Merged"), t("Left"), t("Tests"), t("Failed"), t("Tested again"), t("Cost")].map((h) => (
                            <th key={h} scope="col">
                              {h}
                            </th>
                          ))}
                        </tr>
                      </thead>
                      <tbody>
                        {each.map((d) => (
                          <tr key={d.day}>
                            <th scope="row">
                              <time>{shortDate(d.day)}</time>
                            </th>
                            {[d.merged, d.removed, d.tests, d.failed, d.retests].map((n, i) => (
                              <td key={i}>{number(n)}</td>
                            ))}
                            <td>{money(d.cost)}</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                </details>
              </Section>
              {why.length > 0 && (
                <Section title={t("Why some left")}>
                  <ul className="queue-counts">
                    {why.map((c) => (
                      <li key={c.cause}>
                        {causes[c.cause]} <span className="tabular">{number(c.times)}</span>
                      </li>
                    ))}
                  </ul>
                </Section>
              )}
              {unreliable.length > 0 && (
                <Section title={t("Unreliable checks")}>
                  <p className="muted small">{t("They failed and then passed on the same contents.")}</p>
                  <ul className="queue-counts">
                    {unreliable.map((c) => (
                      <li key={c.check}>
                        <bdi className="mono">{c.check}</bdi> <span className="tabular">{number(c.times)}</span>
                      </li>
                    ))}
                  </ul>
                </Section>
              )}
            </>
          );
        }}
      </Loaded>
    </>
  );
}
