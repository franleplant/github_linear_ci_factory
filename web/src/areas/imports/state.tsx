import type { Import } from "../../api/ops.gen";
import { t } from "../../text";
import { type Mark, StatusMark, type Tone } from "../../ui";

/** Looking for what is new belongs to being kept in step, and is not worth showing each time. */
export const inStep = (i: Pick<Import, "state" | "step">): boolean => i.step != null && i.state !== "ready" && i.state !== "stopped" && i.state !== "failed";

export function ImportState(p: { of: Pick<Import, "state" | "step"> }) {
  const all: Record<Import["state"], { mark: Mark; tone?: Tone; name: string }> = {
    reading: { mark: "half", tone: "active", name: t("Reading") },
    ready: { mark: "warn", tone: "wait", name: t("Ready to look at") },
    writing: { mark: "half", tone: "active", name: t("Importing") },
    stopped: { mark: "paused", name: t("Stopped") },
    done: { mark: "done", tone: "good", name: t("Imported") },
    failed: { mark: "failed", tone: "bad", name: t("Failed") },
  };
  const step = p.of.step;
  const problem = step?.problem ? { mark: "failed" as Mark, tone: "bad" as Tone, name: t("Not in step") } : null;
  const { mark, tone, name } = step && inStep(p.of) ? (problem ?? { mark: "done", tone: "good", name: t("In step") }) : all[p.of.state];
  return (
    <StatusMark mark={mark} {...(tone ? { tone } : {})}>
      {name}
    </StatusMark>
  );
}
