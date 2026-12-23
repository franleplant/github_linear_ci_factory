import type { Ticket } from "../../api/ops.gen";
import { t } from "../../text";
import { StatusMark, useNames } from "../../ui";

const states = {
  backlog: ["dashed", t("Backlog")],
  not_started: ["empty", t("Not started")],
  in_progress: ["half", t("In progress")],
  done: ["done", t("Done")],
  cancelled: ["crossed", t("Cancelled")],
} as const;

export function State(p: { ticket: Ticket }) {
  const name = useNames();
  const { status, hold } = p.ticket;
  if (hold)
    return (
      <StatusMark mark="half" tone="active">
        {t("In progress, {name}", { name: name(hold.holder) })}
      </StatusMark>
    );
  const [mark, word] = states[status];
  return (
    <StatusMark mark={mark} {...(status === "done" ? { tone: "good" as const } : {})}>
      {word}
    </StatusMark>
  );
}
