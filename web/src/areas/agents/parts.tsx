// What the pages of this area share: money, and how runs and steps are drawn.
import type { RunState, StepState } from "../../api/ops.gen";
import { number, t } from "../../text";
import { type Mark, StatusMark, type Tone } from "../../ui";

/** An amount in millionths of a dollar. Small ones keep the digits that matter. */
export function dollars(millionths: number): string {
  const n = millionths / 1e6;
  const digits = n !== 0 && Math.abs(n) < 1 ? 3 : 2;
  return number(n, { style: "currency", currency: "USD", minimumFractionDigits: Math.min(digits, 2), maximumFractionDigits: digits });
}

type Look = [Mark, Tone | undefined, string];
const runs: Record<RunState, Look> = {
  queued: ["empty", undefined, t("In line")],
  running: ["half", "active", t("Running")],
  waiting: ["paused", undefined, t("Waiting")],
  paused: ["paused", "wait", t("Paused")],
  cancelling: ["half", "wait", t("Cleaning up")],
  succeeded: ["done", "good", t("Succeeded")],
  failed: ["failed", "bad", t("Failed")],
  cancelled: ["crossed", undefined, t("Cancelled")],
};
const steps: Record<StepState, Look> = {
  pending: ["empty", undefined, t("Not started")],
  running: ["half", "active", t("Running")],
  waiting: ["paused", "wait", t("Waiting")],
  unknown: ["warn", "wait", t("Nobody knows if it was done")],
  succeeded: ["done", "good", t("Succeeded")],
  failed: ["failed", "bad", t("Failed")],
  skipped: ["dashed", undefined, t("Skipped")],
  cancelled: ["crossed", undefined, t("Cancelled")],
};
function Shown(p: { look: Look }) {
  const [mark, tone, name] = p.look;
  return (
    <StatusMark mark={mark} {...(tone ? { tone } : {})}>
      {name}
    </StatusMark>
  );
}
export const RunMark = (p: { state: RunState }) => <Shown look={runs[p.state]} />;
export const StepMark = (p: { state: StepState }) => <Shown look={steps[p.state]} />;
