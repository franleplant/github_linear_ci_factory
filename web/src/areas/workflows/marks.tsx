// How states look wherever they appear. Loaded with the first page, so it stays small.
import type { CheckState, Deployment, DeploymentState, Door, DoorState, Run, RunState, StepState, WorkflowStatus } from "../../api/ops.gen";
import { number, t } from "../../text";
import { type Mark, StatusMark, type Tone } from "../../ui";

type Look = { mark: Mark; name: string; tone?: Tone };
const show = ({ mark, name, tone }: Look) => (
  <StatusMark mark={mark} {...(tone ? { tone } : {})}>
    {name}
  </StatusMark>
);

export const runStates: Record<RunState, Look> = {
  queued: { mark: "dashed", name: t("In line"), tone: "wait" },
  running: { mark: "half", name: t("Running"), tone: "active" },
  waiting: { mark: "paused", name: t("Waiting"), tone: "wait" },
  paused: { mark: "paused", name: t("Paused"), tone: "wait" },
  cancelling: { mark: "half", name: t("Cleaning up"), tone: "active" },
  succeeded: { mark: "done", name: t("Succeeded"), tone: "good" },
  failed: { mark: "failed", name: t("Failed"), tone: "bad" },
  cancelled: { mark: "crossed", name: t("Cancelled") },
};
export const RunMark = (p: { run: Pick<Run, "state"> }) => show(runStates[p.run.state]);

export const stepStates: Record<StepState, Look> = {
  pending: { mark: "empty", name: t("Not started") },
  running: { mark: "half", name: t("Running"), tone: "active" },
  waiting: { mark: "paused", name: t("Waiting"), tone: "wait" },
  succeeded: { mark: "done", name: t("Succeeded"), tone: "good" },
  failed: { mark: "failed", name: t("Failed"), tone: "bad" },
  skipped: { mark: "crossed", name: t("Skipped") },
  cancelled: { mark: "crossed", name: t("Cancelled") },
  unknown: { mark: "warn", name: t("Unknown"), tone: "wait" },
};
export const StepMark = (p: { state: StepState }) => show(stepStates[p.state]);

const checkStates: Record<CheckState, Look> = {
  running: { mark: "half", name: t("Running"), tone: "active" },
  passed: { mark: "done", name: t("Passed"), tone: "good" },
  failed: { mark: "failed", name: t("Failed"), tone: "bad" },
  none: { mark: "empty", name: t("No result") },
};
export const CheckMark = (p: { state: CheckState }) => show(checkStates[p.state]);

const workflowStates: Record<WorkflowStatus, Look> = {
  on: { mark: "done", name: t("On"), tone: "good" },
  draft: { mark: "dashed", name: t("Never turned on") },
  paused: { mark: "paused", name: t("Paused"), tone: "wait" },
  removed: { mark: "crossed", name: t("Removed") },
};
export const WorkflowMark = (p: { status: WorkflowStatus }) => show(workflowStates[p.status]);

const doorStates: Record<DoorState, Look> = {
  starting: { mark: "half", name: t("Getting ready"), tone: "active" },
  open: { mark: "done", name: t("Open"), tone: "good" },
  closed: { mark: "empty", name: t("Closed") },
};
export const DoorMark = (p: { door: Pick<Door, "state"> }) => show(doorStates[p.door.state]);

const deploymentStates: Record<DeploymentState, Look> = {
  approval: { mark: "paused", name: t("Waits for approval"), tone: "wait" },
  waiting: { mark: "dashed", name: t("In line"), tone: "wait" },
  in_progress: { mark: "half", name: t("Going out"), tone: "active" },
  paused: { mark: "paused", name: t("Paused"), tone: "wait" },
  live: { mark: "done", name: t("Live"), tone: "good" },
  rolling_back: { mark: "half", name: t("Going back"), tone: "wait" },
  rolled_back: { mark: "crossed", name: t("Rolled back"), tone: "bad" },
  failed: { mark: "failed", name: t("Failed"), tone: "bad" },
  replaced: { mark: "empty", name: t("Replaced") },
  rejected: { mark: "crossed", name: t("Refused") },
  withdrawn: { mark: "crossed", name: t("Withdrawn") },
};
/** How much of the target has it, in percent. */
export const percentOut = (d: Pick<Deployment, "done" | "parts">): number => (d.done > 0 ? (d.parts[d.done - 1] ?? 100) : 0);
export function DeploymentMark(p: { state: DeploymentState; percent?: number }) {
  const look = deploymentStates[p.state];
  const partly = p.percent !== undefined && ["in_progress", "paused", "rolling_back"].includes(p.state);
  return show(partly ? { ...look, name: t("{state}, {percent} out", { state: look.name, percent: number((p.percent ?? 0) / 100, { style: "percent" }) }) } : look);
}
