// How a kind of step went so far for an agent, and what that speaks for (FAC-35): the same words on its own page,
// on the page of all agents, and as the reason that is offered to whoever goes by it.
import { Link } from "react-router";
import { useRead } from "../../api/client";
import type { StepRecord } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { Reference, StatusMark } from "../../ui";

/** Such as "7 merged, 2 went badly". */
export function went(r: StepRecord): string {
  const answered = r.approved + r.refused;
  return [
    ...(r.merged > 0 ? [plural(r.merged, { one: "{n} merged", other: "{n} merged" }), r.bad > 0 ? plural(r.bad, { one: "{n} went badly", other: "{n} went badly" }) : t("none went badly")] : []),
    ...(answered > 0 ? [plural(r.approved, { one: "{n} approved", other: "{n} approved" }), r.refused > 0 ? plural(r.refused, { one: "{n} refused", other: "{n} refused" }) : t("none refused")] : []),
  ].join(", ");
}

/** What the record speaks for, and the work that says so. */
export function SpeaksFor(p: { record: StepRecord }) {
  const { propose, over } = p.record;
  if (!propose) return null;
  return (
    <>
      {propose === "asks" ? (
        <StatusMark mark="warn" tone="bad">{t("The record speaks for asking first")}</StatusMark>
      ) : (
        <StatusMark mark="done" tone="good">{t("The record speaks for letting it decide")}</StatusMark>
      )}
      <WentBadly over={over} />
    </>
  );
}
export function WentBadly(p: { over: string[] }) {
  return p.over.map((s) => (
    <span key={s} className="finger">
      <Reference subject={s} plain />
    </span>
  ));
}

/** For the overview: that some agents should be looked at. Nothing if there is nothing to decide. */
export function AloneInShort() {
  const agents = useRead("approvals.of_agents", {}).data?.agents ?? [];
  const n = agents.filter((a) => a.can_change && a.steps.some((s) => s.record?.propose)).length;
  if (n === 0) return null;
  return (
    <p className="speaks">
      <StatusMark mark="paused" tone="wait">{plural(n, { one: "The record speaks for a change in what {n} agent does alone.", other: "The record speaks for a change in what {n} agents do alone." })}</StatusMark>{" "}
      <Link to="/agents/alone">{t("Decide")}</Link>
    </p>
  );
}
