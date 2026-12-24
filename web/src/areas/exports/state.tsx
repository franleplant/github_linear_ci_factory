import type { Export } from "../../api/ops.gen";
import { t } from "../../text";
import { type Mark, StatusMark, type Tone } from "../../ui";

export const named = (e: Pick<Export, "of" | "private">): string =>
  e.of === "mine" ? t("What is someone's own") : e.private ? t("The organization, with private conversations") : t("The organization");

export type Step = "announced" | "making" | "ready" | "failed" | "stopped" | "expired";
/** The name of the state, without what belongs to it. */
export const step = (e: Pick<Export, "state">): Step => (typeof e.state === "string" ? e.state : (Object.keys(e.state)[0] as Step));

export function ExportState(p: { of: Pick<Export, "state"> }) {
  const all: Record<Step, { mark: Mark; tone?: Tone; name: string }> = {
    announced: { mark: "warn", tone: "wait", name: t("Announced") },
    making: { mark: "half", tone: "active", name: t("Being made") },
    ready: { mark: "done", tone: "good", name: t("Ready") },
    failed: { mark: "failed", tone: "bad", name: t("Failed") },
    stopped: { mark: "paused", name: t("Deleted") },
    expired: { mark: "paused", name: t("Deleted after a week") },
  };
  const { mark, tone, name } = all[step(p.of)];
  return (
    <StatusMark mark={mark} {...(tone ? { tone } : {})}>
      {name}
    </StatusMark>
  );
}
