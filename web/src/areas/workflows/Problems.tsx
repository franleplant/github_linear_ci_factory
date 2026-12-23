// What fails now. Each problem is shown once, however many runs it made fail (WF-12).
import { Link } from "react-router";
import { useRead } from "../../api/client";
import type { FailingStep } from "../../api/ops.gen";
import { plural, rich, t } from "../../text";
import { StatusMark, Time } from "../../ui";

export function Failing(p: { workflow: string }) {
  const all = useRead("workflows.problems", { workflow: p.workflow }).data?.items ?? [];
  if (all.length === 0) return null;
  const one = (x: FailingStep) => (
    <li key={`${x.on} ${x.step}`}>
      <StatusMark mark="failed" tone="bad">
        {x.step ? rich("{step} fails since {when}", { step: <bdi>{x.step}</bdi>, when: <Time at={x.first_at} /> }) : rich("Runs fail since {when}", { when: <Time at={x.first_at} /> })}
      </StatusMark>
      {x.on && <span className="mono">{x.on.slice(x.on.indexOf("/") + 1)}</span>}
      <span className="muted">{plural(x.times, { one: "in {n} run", other: "in {n} runs" })}</span>
      <Link to={`/workflows/run/${x.first_run}`}>{t("First")}</Link>
      {x.last_run !== x.first_run && <Link to={`/workflows/run/${x.last_run}`}>{t("Latest")}</Link>}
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
  return new Set(useRead("workflows.problems", place ? { place } : {}).data?.items.map((x) => x.workflow));
}
