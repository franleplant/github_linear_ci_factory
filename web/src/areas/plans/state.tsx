// How projects look wherever they appear.
import type { Forecast, Health, Project, ProjectState } from "../../api/ops.gen";
import { t } from "../../text";
import { type Mark, StatusMark, Tag, type Tone } from "../../ui";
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

/** Where a project stands. While it goes on, what its lead says about it is worth more than that it does. */
export function Standing(p: { project: Pick<Project, "state" | "health"> }) {
  const { state, health } = p.project;
  const { mark, name, tone } = state === "active" && health ? healths[health] : states[state];
  return (
    <StatusMark mark={mark} {...(tone ? { tone } : {})}>
      {name}
    </StatusMark>
  );
}

export const likely = (f: Forecast): string =>
  f.early === f.late ? t("Likely done around {day}", { day: dayName(f.early) }) : t("Likely done between {early} and {late}", { early: dayName(f.early), late: dayName(f.late) });

/** Said only where the numbers and the target disagree. */
export const Late = (p: { late: boolean }) => (p.late ? <Tag tone="wait">{t("Likely late")}</Tag> : null);
