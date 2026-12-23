import type { Import } from "../../api/ops.gen";
import { t } from "../../text";
import { type Mark, StatusMark, type Tone } from "../../ui";

export function ImportState(p: { of: Pick<Import, "state"> }) {
  const all: Record<Import["state"], { mark: Mark; tone?: Tone; name: string }> = {
    reading: { mark: "half", tone: "active", name: t("Reading") },
    ready: { mark: "warn", tone: "wait", name: t("Ready to look at") },
    writing: { mark: "half", tone: "active", name: t("Importing") },
    stopped: { mark: "paused", name: t("Stopped") },
    done: { mark: "done", tone: "good", name: t("Imported") },
    failed: { mark: "failed", tone: "bad", name: t("Failed") },
  };
  const { mark, tone, name } = all[p.of.state];
  return (
    <StatusMark mark={mark} {...(tone ? { tone } : {})}>
      {name}
    </StatusMark>
  );
}
