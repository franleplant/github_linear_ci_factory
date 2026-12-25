// How projects look wherever they appear.
import type { Doubt, Forecast, Health, Movement, ProjectState, Project, GoalStand } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { type Mark, Notice, References, StatusMark, Tag, Time, type Tone, Who } from "../../ui";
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
  finished: { mark: "done", name: t("Finished"), tone: "good" },
};
const doubts: Record<Doubt, string> = {
  work_is_left: t("Marked as over, but work is left"),
  is_worked_on: t("Not marked as active, but worked on"),
  is_stuck: t("Said to be going, but stuck"),
  is_late: t("Said to be on track, but likely late"),
  is_finished: t("Said to be in trouble, but finished"),
};

/** How a goal stands by what happened to its tickets. What someone typed about it is shown elsewhere, as theirs. */
export function Standing(p: { now: Movement; over?: boolean }) {
  // One that is over only stands out when the record disagrees.
  const { mark, name, tone } = p.over && !p.now.doubt ? { mark: "done" as const, name: t("Over"), tone: undefined } : stands[p.now.stand];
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
  const { stand, workers, silent = [], waiting, waits_for, on_agents, ready, blocked, quiet_since, doubt } = p.now;
  return (
    <div className="stacked">
      {doubt && (
        <Notice title={doubts[doubt]}>
          <p>{t("What someone set or said is kept as theirs. This comes from what happened to its tickets.")}</p>
        </Notice>
      )}
      {waiting > 0 && (
        <div className="stacked">
          <p>{plural(waiting, { one: "1 ticket waits for a person's answer or review.", other: "{n} tickets wait for a person's answer or review." })}</p>
          <References subjects={waits_for} />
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
            <Who key={w} id={w} />
          ))}
          {silent.length > 0 && <span className="muted">{silent.length === workers.length ? t("Nothing was heard from them for hours.") : plural(silent.length, { one: "Nothing was heard from 1 of them for hours.", other: "Nothing was heard from {n} of them for hours." })}</span>}
        </p>
      ) : (
        !p.over && ["stuck", "not_begun", "moves"].includes(stand) && (
          <p className="ticket-meta muted">
            <span>{t("Nobody works on it now.")}</span>
            {ready > 0 && <span>{plural(ready, { one: "1 ticket is ready to be taken.", other: "{n} tickets are ready to be taken." })}</span>}
            {ready === 0 && blocked > 0 && <span>{plural(blocked, { one: "1 ticket waits on other work.", other: "{n} tickets wait on other work." })}</span>}
            {ready === 0 && blocked === 0 && <span>{t("What is left is not ready to be taken.")}</span>}
          </p>
        )
      )}
      {quiet_since && !p.over && (
        <p className="muted">
          {t("Something last moved")} <Time at={quiet_since} />
        </p>
      )}
    </div>
  );
}

export const likely = (f: Forecast): string =>
  f.early === f.late ? t("Likely done around {day}", { day: dayName(f.early) }) : t("Likely done between {early} and {late}", { early: dayName(f.early), late: dayName(f.late) });

/** Said only where the numbers and the target disagree. */
export const Late = (p: { late: boolean }) => (p.late ? <Tag tone="wait">{t("Likely late")}</Tag> : null);
