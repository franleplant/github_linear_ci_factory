import type { Decision } from "../../api/ops.gen";
import { rich, t } from "../../text";
import { StatusMark } from "../../ui";

/** How a question stands. Lists of other areas show it too, so it is there without the page. */
export function DecisionState(p: { decision: Decision }) {
  const d = p.decision;
  const chosen = d.options[d.chosen ?? -1]?.label ?? "";
  if (d.state === "open")
    return (
      <StatusMark mark="paused" tone="wait">
        {t("Waits for an answer")}
      </StatusMark>
    );
  // What was decided first and does not hold any more is no longer a decision to go by.
  if (d.state === "answered" && d.replaced_by) return <StatusMark mark="crossed">{rich("Decided at first: {option}", { option: <bdi key="o">{chosen}</bdi> })}</StatusMark>;
  if (d.state === "answered")
    return (
      <StatusMark mark="done" tone="good">
        {rich("Decided: {option}", { option: <bdi key="o">{chosen}</bdi> })}
      </StatusMark>
    );
  if (d.state === "withdrawn") return <StatusMark mark="crossed">{t("Withdrawn")}</StatusMark>;
  return <StatusMark mark="crossed">{chosen ? rich("Nobody answered in time. Taken: {option}", { option: <bdi key="o">{chosen}</bdi> }) : t("Nobody answered in time")}</StatusMark>;
}
