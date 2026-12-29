// What someone can do about a goal that will miss its target: do less, move the day, or let it be late.
// It stands under the reasons on the goal's page, and in the inbox of whoever leads it.
import { Scissors } from "lucide-react";
import type { ReactNode } from "react";
import { Link } from "react-router";
import { useRead } from "../../api/client";
import type { Ops } from "../../api/ops.gen";
import { t } from "../../text";
import { Act, FormButton, References, TextField } from "../../ui";

type Detail = Ops["projects.get"]["output"];

export function MoveTarget(p: { project: Detail["project"]; to?: string | undefined; onDone?: () => void }) {
  const { id, target } = p.project;
  return (
    <FormButton op="projects.edit" label={t("Move the target")} editing={`project:${id}`} submit={t("Move the target")} input={(form) => ({ project: id, target: String(form.get("target")) })} {...(p.onDone ? { onDone: p.onDone } : {})}>
      <TextField name="target" label={t("Target date")} type="date" required defaultValue={p.to ?? target ?? ""} hint={t("The project keeps what it was before.")} />
    </FormButton>
  );
}
/** Where nothing says when it will be done, any day is offered and not one that cannot hold. */
export function LateSteps(p: { detail: Detail; /** They were told, or lead it, and have not said that it stays. */ keeps: boolean; leads?: boolean; children?: ReactNode }) {
  const { project, forecast } = p.detail;
  return (
    <div className="actions">
      <Link className={p.leads ? "button primary" : "button"} to={`/plans/p/${project.id}/less`}>
        <Scissors aria-hidden="true" />
        {t("Choose what to leave out")}
      </Link>
      <MoveTarget project={project} to={forecast?.late} />
      {p.keeps && (
        <Act
          op="projects.keep_target"
          input={{ project: project.id }}
          of={project.name}
          done={t("The target stays. You hear of it again if it gets much later.")}
        />
      )}
      {p.children}
    </div>
  );
}
/** In the inbox: what waits for them first, because without it nothing goes on. */
export function LateNeed(p: { project: string; children: ReactNode }) {
  const detail = useRead("projects.get", { project: p.project }).data;
  if (!detail) return null;
  const asked = detail.now.for_you ?? [];
  return (
    <>
      {asked.length > 0 && <References subjects={asked} />}
      <LateSteps detail={detail} keeps leads={asked.length === 0}>
        {p.children}
      </LateSteps>
    </>
  );
}
