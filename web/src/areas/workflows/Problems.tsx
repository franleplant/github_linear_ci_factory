// What fails now. Each problem is shown once, however many runs it made fail (WF-12).
import { Link, useNavigate } from "react-router";
import { useAll, useRead } from "../../api/client";
import type { FailingStep, WorkflowDefinition } from "../../api/ops.gen";
import { plural, rich, t } from "../../text";
import { Act, StatusMark, Time } from "../../ui";

export function Failing(p: { workflow: string; version: number; steps: WorkflowDefinition["steps"] }) {
  const go = useNavigate();
  const all = useAll("workflows.problems", { workflow: p.workflow }).data?.items ?? [];
  // Once someone changed it, the last run that failed can go on with the change.
  const failed = all.find((x) => !x.on)?.last_run ?? "";
  const last = useRead("runs.get", { run: failed }, failed !== "").data?.run;
  const changed = last && !last.contents && last.version < p.version;
  if (all.length === 0) return null;
  const one = (x: FailingStep) => (
    <li key={`${x.on} ${x.step}`}>
      <StatusMark mark="failed" tone="bad">
        {x.step ? rich("{step} fails since {when}", { step: <bdi>{p.steps?.find((s) => s.id === x.step)?.name || x.step}</bdi>, when: <Time at={x.first_at} /> }) : rich("Runs fail since {when}", { when: <Time at={x.first_at} /> })}
      </StatusMark>
      {x.on && <span className="mono">{x.on.slice(x.on.indexOf("/") + 1)}</span>}
      <span className="muted">{plural(x.times, { one: "in {n} run", other: "in {n} runs" })}</span>
      <Link to={`/workflows/run/${x.first_run}`}>{t("First")}</Link>
      {x.last_run !== x.first_run && <Link to={`/workflows/run/${x.last_run}`}>{t("Latest")}</Link>}
      {changed && x.last_run === last.id && <Act op="runs.rerun" input={{ run: last.id, from_failed: true, changed }} label={t("Run again with the change")} compact onDone={(r) => void go(`/workflows/run/${r.id}`)} />}
    </li>
  );
  return (
    <ul className="failing notice boxed" aria-label={t("What fails now")}>
      {all.map(one)}
    </ul>
  );
}

/** The workflows of a place, or of all, in which something fails now. */
export function useFailing(place: string | undefined): Set<string> {
  return new Set(useAll("workflows.problems", place ? { place } : {}).data?.items.map((x) => x.workflow));
}
