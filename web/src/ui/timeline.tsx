import { type ReactNode, useEffect, useRef } from "react";
import { Link } from "react-router";
import { shortDate, t } from "../text";

const DAY = 86_400_000;
const at = (day: string): number => Date.parse(`${day}T00:00:00Z`) / DAY;
const today = (): number => Math.floor(Date.now() / DAY);
const noon = (day: number): number => (day + 0.5) * DAY;
const name = (day: number): string => shortDate(noon(day));
/** Without the year, which the days around it make clear. */
const short = (day: number): string => shortDate(noon(day), noon(day));

export type Span = {
  id: string;
  title: string;
  to: string;
  /** `YYYY-MM-DD`. With only one of these, it is a single day. */
  start?: string | null | undefined;
  end?: string | null | undefined;
  /** When it is likely to be done, first at best and then at worst. */
  likely?: [string, string] | undefined;
  /** In percent. */
  done?: number | undefined;
  late?: boolean | undefined;
  /** Beside the title. */
  note?: ReactNode;
};
const daysOf = (s: Span): number[] => [s.start, s.end, ...(s.likely ?? [])].flatMap((d) => (d ? [at(d)] : []));

/** Months or weeks to rule the page with, whichever leaves room to read them. */
function rules(from: number, to: number): number[] {
  const out: number[] = [];
  if (to - from > 120) {
    const d = new Date(from * DAY);
    for (let m = new Date(Date.UTC(d.getUTCFullYear(), d.getUTCMonth() + 1, 1)); m.getTime() / DAY < to; m.setUTCMonth(m.getUTCMonth() + 1)) out.push(m.getTime() / DAY);
  } else {
    // Mondays. The first day counted from is a Thursday.
    for (let d = from + ((11 - (from % 7)) % 7); d < to; d += 7) out.push(d);
  }
  return out;
}

/**
 * Things against the calendar. A solid bar is what was planned. A dashed one is when it is likely
 * to be done. What has no dates is not here, so list it somewhere else.
 */
export function Timeline(p: { label: string; groups: { name?: ReactNode; key: string; spans: Span[] }[] }) {
  const box = useRef<HTMLElement>(null);
  const now = today();
  const all = p.groups.flatMap((g) => g.spans.flatMap(daysOf));
  const from = Math.min(now, ...all) - 7;
  const to = Math.max(now, ...all) + 14;
  const share = (day: number): string => `${((day - from) / (to - from)) * 100}%`;
  const lines = rules(from, to);
  // Begins where today is, with a little of what was before it.
  useEffect(() => {
    const e = box.current;
    const mark = e?.querySelector(".today");
    if (e && mark) e.scrollBy({ left: mark.getBoundingClientRect().left - e.getBoundingClientRect().left - e.clientWidth * 0.5 });
  }, []);
  return (
    <section className="timeline" aria-label={p.label} tabIndex={0} ref={box}>
      <div className="calendar" style={{ minInlineSize: `calc(var(--names) + ${Math.max(20, (to - from) * (to - from > 120 ? 0.35 : to - from > 45 ? 0.55 : 0.9))}rem)` }}>
        <div className="days" aria-hidden="true">
          {lines.map((d) => (
            <span key={d} style={{ insetInlineStart: share(d) }}>
              <time>{short(d)}</time>
            </span>
          ))}
          <i className="today" style={{ insetInlineStart: share(now) }} />
        </div>
        {p.groups.map((g) => (
          <div key={g.key} className="timeline-lane">
            {g.name && <div className="lane-name">{g.name}</div>}
            <ul>
              {g.spans.map((s) => {
                const days = [s.start, s.end].flatMap((d) => (d ? [at(d)] : []));
                const [a, b] = [Math.min(...days), Math.max(...days) + 1];
                return (
                  <li key={s.id}>
                    <div className="span-name">
                      <Link to={s.to} dir="auto">
                        {s.title}
                      </Link>
                      {s.note}
                      <span className="unseen">
                        {s.start && t("Starts {day}.", { day: name(at(s.start)) })} {s.end && t("Until {day}.", { day: name(at(s.end)) })}{" "}
                        {s.likely && t("Likely done between {early} and {late}.", { early: name(at(s.likely[0])), late: name(at(s.likely[1])) })}
                      </span>
                    </div>
                    <div className="span-days" aria-hidden="true">
                      {days.length > 0 && (
                        <b className="span-bar" style={{ insetInlineStart: share(a), inlineSize: `calc(${share(b)} - ${share(a)})` }} title={t("{first} to {last}", { first: name(a), last: name(b - 1) })}>
                          {s.done !== undefined && <i style={{ inlineSize: `${s.done}%` }} />}
                        </b>
                      )}
                      {s.likely && (
                        <b
                          className="likely"
                          data-late={s.late}
                          style={{ insetInlineStart: share(at(s.likely[0])), inlineSize: `calc(${share(at(s.likely[1]) + 1)} - ${share(at(s.likely[0]))})` }}
                          title={t("Likely done between {early} and {late}.", { early: name(at(s.likely[0])), late: name(at(s.likely[1])) })}
                        />
                      )}
                    </div>
                  </li>
                );
              })}
            </ul>
          </div>
        ))}
      </div>
    </section>
  );
}

/** How far something has come. The number is always there in words too. */
export function Share(p: { percent: number; label: string }) {
  return (
    <span className="share">
      <span className="share-bar" aria-hidden="true">
        <i style={{ inlineSize: `${p.percent}%` }} />
      </span>
      <span className="tabular">{p.label}</span>
    </span>
  );
}
