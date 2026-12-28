// What moved the end of a project away from the plan (PLAN-6, PLAN-9): in a few words beside its name,
// and in full on its page.
import type { Movement, Slip, TargetMoved } from "../../api/ops.gen";
import { plural, rich, shortDate, t } from "../../text";
import { By, Reference, Who, useNow } from "../../ui";
import { dayName } from "../tickets/state";

const DAY = 86_400_000;
const days = (from: string, to: string): number => Math.round((Date.parse(to) - Date.parse(from)) / DAY);

/** By how many days the target moved back in all. */
export function movedBy(moved: TargetMoved[]): number {
  const [first, last] = [moved[0]?.from, moved.at(-1)?.to];
  return first && last ? days(first, last) : 0;
}

/** The one thing that explains most, for a list. The project's page has all of them. */
export function Reason(p: { now: Movement; slip: Slip | undefined }) {
  const now = useNow();
  const { late, grown, waited, moved = [] } = p.slip ?? {};
  const [first] = p.now.after ?? [];
  const by = movedBy(moved);
  const quiet = p.now.stand === "stuck" && p.now.quiet_since ? Math.floor((now - p.now.quiet_since) / DAY) : 0;
  if (!first && !late && by < 7) return null;
  return (
    <span className="muted small reason finger">
      {first ? (
        rich("After {project}", { project: <Reference key="project" subject={first} plain /> })
      ) : waited && !waited.until ? (
        plural(Math.floor((now - waited.since) / DAY), { one: "Waits 1 day for an answer", other: "Waits {n} days for an answer" })
      ) : grown && grown.tickets.length > 1 ? (
        t("Grew from {before} to {n} tickets", { before: grown.before, n: grown.before + grown.tickets.length })
      ) : by > 0 ? (
        plural(by, { one: "Target moved by 1 day", other: "Target moved by {n} days" })
      ) : quiet > 2 ? (
        plural(quiet, { one: "Nothing moved for 1 day", other: "Nothing moved for {n} days" })
      ) : null}
    </span>
  );
}

/** Every change of a target date, the first plan first. */
export function Moved(p: { moved: TargetMoved[] }) {
  const [first] = p.moved;
  if (!first) return null;
  return (
    <div className="stacked">
      <p>{t("The target was {day} at first.", { day: dayName(first.from) })}</p>
      <ul className="target-moves">
        {p.moved.map((m) => (
          <li key={m.seq} className="muted">
            {m.to
              ? rich("{when}: {who} moved it to {day}", { who: <By key="who" of={m.by} />, day: dayName(m.to), when: shortDate(m.at) })
              : rich("{when}: {who} took it away", { who: <By key="who" of={m.by} />, when: shortDate(m.at) })}
          </li>
        ))}
      </ul>
    </div>
  );
}

export function Reasons(p: { slip: Slip | undefined }) {
  const now = useNow();
  const { grown, waited, moved = [] } = p.slip ?? {};
  if (!grown && !waited && moved.length === 0) return null;
  const long = waited ? Math.floor(((waited.until ?? now) - waited.since) / DAY) : 0;
  return (
    <ul className="why-late">
      {waited && (
        <li>
          {waited.until
            ? plural(long, { one: "Its work waited 1 day for an answer:", other: "Its work waited {n} days for an answer:" })
            : plural(long, { one: "Its work has waited 1 day for an answer:", other: "Its work has waited {n} days for an answer:" })}{" "}
          <Reference subject={waited.on} plain />
        </li>
      )}
      {grown && (
        <li>
          {t("It grew from {before} to {n} tickets after it began.", { before: grown.before, n: grown.before + grown.tickets.length })}{" "}
          <span className="muted ticket-meta">
            {grown.adders.map((a) => (
              <span key={a.member}>{rich("{who} added {n}", { who: <Who key="who" id={a.member} />, n: a.tickets })}</span>
            ))}
          </span>
        </li>
      )}
      {moved.length > 0 && (
        <li>
          <Moved moved={moved} />
        </li>
      )}
    </ul>
  );
}
