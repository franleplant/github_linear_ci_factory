// How projects look wherever they appear.
import type { Doubt, Forecast, Health, Lateness, Movement, ProjectState, Project, GoalStand } from "../../api/ops.gen";
import { plural, shortDate, t } from "../../text";
import { type Mark, References, StatusMark, Tag, Time, type Tone, usePrefs, Who } from "../../ui";
import { dayName } from "../tickets/state";

export const states: Record<ProjectState, { mark: Mark; name: string; tone?: Tone }> = {
  planned: { mark: "empty", name: t("Planned") },
  active: { mark: "half", name: t("Active"), tone: "active" },
  paused: { mark: "paused", name: t("Paused"), tone: "wait" },
  done: { mark: "done", name: t("Done"), tone: "good" },
  cancelled: { mark: "crossed", name: t("Cancelled") },
};
export const healths: Record<Health, { mark: Mark; name: string; tone: Tone }> = {
  on_track: { mark: "done", name: t("On track"), tone: "good" },
  at_risk: { mark: "warn", name: t("At risk"), tone: "wait" },
  off_track: { mark: "failed", name: t("Off track"), tone: "bad" },
};
export const isOver = (p: Pick<Project, "state">): boolean => p.state === "done" || p.state === "cancelled";

const stands: Record<GoalStand, { mark: Mark; name: string; tone?: Tone }> = {
  empty: { mark: "dashed", name: t("No tickets") },
  not_begun: { mark: "empty", name: t("Not begun") },
  moves: { mark: "half", name: t("Moving"), tone: "active" },
  paused: { mark: "paused", name: t("Paused"), tone: "wait" },
  waits_for_person: { mark: "paused", name: t("Waits for a person"), tone: "wait" },
  stuck: { mark: "warn", name: t("Stuck"), tone: "bad" },
  finished: { mark: "done", name: t("All tickets closed") },
};
const doubts: Record<Doubt, string> = {
  work_is_left: t("Marked as over, but work is left"),
  is_worked_on: t("Not marked as active, but worked on"),
  is_stuck: t("Said to be going, but stuck"),
  is_late: t("Said to be on track, but likely late"),
  is_finished: t("Said to be in trouble, but finished"),
};

/** Something else has its turn before it, or a day has to come, and nobody works on this one. */
export const waitsItsTurn = (now: Movement): boolean => Boolean(now.comes_later) || (now.after ?? []).length > 0 && (now.stand === "stuck" || now.stand === "not_begun");

/** How a goal stands by what happened to its tickets. What someone typed about it is shown elsewhere, as theirs. */
export function Standing(p: { now: Movement; over?: boolean }) {
  // One that is over only stands out when the record disagrees, and one that comes after another is not stuck.
  const { mark, name, tone } =
    p.over && !p.now.doubt ? { mark: "done" as const, name: t("Over"), tone: undefined } : waitsItsTurn(p.now) ? { mark: "paused" as const, name: t("Comes later"), tone: undefined } : p.now.stand === "waits_for_person" && (p.now.for_you ?? []).length > 0 ? { ...stands.waits_for_person, name: t("Waits for you") } : stands[p.now.stand];
  return (
    <StatusMark mark={mark} {...(tone ? { tone } : {})}>
      {name}
    </StatusMark>
  );
}
/** Beside how it stands, which says already that it is stuck. */
export const Doubted = (p: { now: Movement }) => (p.now.doubt && p.now.doubt !== "is_stuck" ? <Tag tone="wait">{doubts[p.now.doubt]}</Tag> : null);

/** Why a goal stands as it does, and who works on it. */
export function HowItStands(p: { now: Movement; over: boolean }) {
  const { stand, silent = [], held_up = [], stopped = 0, stopped_at = [], could_not_begin = 0, could_not_begin_at = [], waiting, waits_for, for_you = [], on_agents, ready, blocked, quiet_since, doubt, after = [], behind = [], until } = p.now;
  const { full } = usePrefs();
  // What others hold waits for a person, which is said above.
  const workers = p.now.workers.filter((w) => !held_up.includes(w));
  // A goal that goes first is named above already.
  const work = behind.filter((s) => !s.startsWith("project:"));
  const later = waitsItsTurn(p.now);
  return (
    <div className="stacked names-only">
      {/* That it is stuck stands beside its name already. */}
      {doubt && doubt !== "is_stuck" && (
        <p>
          <strong>{doubts[doubt]}.</strong> <span className="muted">{t("What someone set or said is kept as theirs. This comes from what happened to its tickets.")}</span>
        </p>
      )}
      {later && !p.over && (
        <div className="stacked">
          {after.length > 0 ? (
            <>
              <p>{t("Nobody works on it, because this has to be done first:")}</p>
              <References subjects={after} />
            </>
          ) : work.length > 0 ? (
            <>
              <p>{t("Nobody works on it, because its tickets wait on this:")}</p>
              <References subjects={work} />
            </>
          ) : until ? (
            <p>{t("Nobody works on it, because what is left was put off until {day}.", { day: shortDate(until) })}</p>
          ) : (
            <p className="muted">{t("Nobody works on it now.")}</p>
          )}
        </div>
      )}
      {waiting > 0 && (
        <div className="stacked">
          <p>
            {waits_for.length > 0 && waits_for.every((s) => for_you.includes(s))
              ? plural(waiting, { one: "1 ticket waits for your answer or review.", other: "{n} tickets wait for your answer or review." })
              : plural(waiting, { one: "1 ticket waits for a person's answer or review.", other: "{n} tickets wait for a person's answer or review." })}
          </p>
          <References subjects={[...for_you, ...waits_for.filter((s) => !for_you.includes(s))]} />
        </div>
      )}
      {on_agents.length > 0 && (
        <div className="stacked">
          <p>{stand === "stuck" ? t("Agents were asked to review these changes hours ago, and have not:") : t("Agents were asked to review these changes:")}</p>
          <References subjects={on_agents} />
        </div>
      )}
      {workers.length > 0 ? (
        <p className="ticket-meta">
          <span className="muted">{t("Working on it")}</span>
          {workers.map((w) => (
            <span key={w} className="ticket-meta">
              <Who id={w} />
              {silent.includes(w) && <span className="muted">{t("silent for hours")}</span>}
            </span>
          ))}
        </p>
      ) : (
        !p.over && !later && ["stuck", "not_begun", "moves", "waits_for_person"].includes(stand) && (
          <p className="ticket-meta muted">
            <span>{t("Nobody works on it now.")}</span>
            {ready > 0 && <span>{plural(ready, { one: "1 ticket is ready to be taken.", other: "{n} tickets are ready to be taken." })}</span>}
            {ready === 0 && blocked > 0 && <span>{plural(blocked, { one: "1 ticket waits on other work.", other: "{n} tickets wait on other work." })}</span>}
            {ready === 0 && blocked === 0 && stand !== "waits_for_person" && <span>{t("What is left is not ready to be taken.")}</span>}
          </p>
        )
      )}
      {stopped > 0 && !p.over && !later && (
        <details className="made-of" open={full}>
          <summary className="muted">{plural(stopped, { one: "Agents stopped at 1 ticket, and nobody went on with it.", other: "Agents stopped at {n} tickets, and nobody went on with them." })}</summary>
          <References subjects={stopped_at} />
        </details>
      )}
      {could_not_begin > 0 && !p.over && !later && (
        <details className="made-of" open={full}>
          <summary className="muted">{plural(could_not_begin, { one: "An agent was given 1 ticket and could not begin.", other: "Agents were given {n} tickets and could not begin." })}</summary>
          <References subjects={could_not_begin_at} />
        </details>
      )}
      {quiet_since && !p.over && !later && stand === "stuck" && (
        <p className="muted">
          {t("Something last moved")} <Time at={quiet_since} />
        </p>
      )}
    </div>
  );
}

export const likely = (f: Forecast): string =>
  f.early === f.late ? t("Likely done around {day}", { day: dayName(f.early) }) : t("Likely done between {early} and {late}", { early: dayName(f.early), late: dayName(f.late) });

/** By how much something misses its target even if the coming weeks go well. */
export const howLate = (late: Lateness): string =>
  late.at_least === 0
    ? t("May be late")
    : late.at_least < 14
      ? plural(late.at_least, { one: "At least 1 day late", other: "At least {n} days late" })
      : plural(Math.floor(late.at_least / 7), { one: "At least 1 week late", other: "At least {n} weeks late" });
/** Said only where the numbers and the target disagree, and loudly only where it can no longer be in time. */
export const Late = (p: { late: Lateness | null | undefined }) => (!p.late ? null : p.late.at_least > 0 ? <Tag tone="wait">{howLate(p.late)}</Tag> : <span className="muted small may-be-late">{howLate(p.late)}</span>);
