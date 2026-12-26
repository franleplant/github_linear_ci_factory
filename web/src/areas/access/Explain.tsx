import { type FormEvent, useState } from "react";
import { useRead } from "../../api/client";
import type { ActionName, Ops, Step } from "../../api/ops.gen";
import { t } from "../../text";
import { Loaded, SelectField, StatusMark, SubjectName, TakenAway, ThingsField, levels } from "../../ui";

const actions: Record<ActionName, string> = {
  view: t("See it"),
  comment: t("Comment"),
  view_transcript: t("See what agents did there"),
  edit: t("Change it"),
  approve: t("Approve"),
  start_workflow: t("Start a workflow"),
  answer_decision: t("Answer a decision"),
  accept_untrusted: t("Accept untrusted content"),
  change_workflow: t("Change a workflow"),
  manage_secrets: t("Manage secrets"),
  allow_secret: t("Let a workflow use a secret"),
  control_runs: t("Control runs"),
  change_access: t("Change who can use it"),
  change_rules: t("Change its rules"),
  close_flag: t("Close a flag on a run"),
  accept_rule_change: t("Accept a change of its rules"),
};
const reasons: Record<Step["reason"], string> = {
  role: t("Through their role"),
  visibility: t("Because of who can read it"),
  given: t("Given to them"),
  team: t("Through a team"),
  own: t("It is their own"),
  not_member: t("Not in the organization"),
  nothing: t("Nothing gives them access"),
  sponsor: t("Not more than whoever answers for it"),
  paused: t("Paused, nobody answers for it"),
  helps: t("Not more than whom it helps"),
  asked_by: t("Not more than who asked"),
  audience: t("Not more than everyone who reads the answer may see"),
  owner: t("Not more than who answers for the workflow"),
  added_by: t("Not more than the agents that added or changed it"),
  limit: t("Limited by the token or run"),
  blocked: t("Blocked by someone who manages it, so they only read"),
  policy: t("Not more than policy lets agents do"),
  closing: t("The organization is being deleted"),
};

/** "Can they do this, and why?" (ACC-7) */
export function Explain(p: { member: string }) {
  const [asked, setAsked] = useState<Ops["access.explain"]["input"]>();
  const answer = useRead("access.explain", asked ?? { member: "", object: "" }, asked !== undefined);
  const submit = (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    const form = new FormData(e.currentTarget);
    setAsked({ member: p.member, object: String(form.get("object")).trim(), action: String(form.get("action")) as ActionName });
  };
  return (
    <>
      <form className="ask-why" onSubmit={submit}>
        <ThingsField name="object" label={t("What it is about")} hint={t("A ticket, a repository, a document or anything else. For a team, type {place}.", { place: "team:core" })} one required />
        <SelectField name="action" label={t("What they would do")} options={Object.entries(actions).map(([value, name]) => ({ value, name }))} />
        <button type="submit" className="button" aria-busy={answer.isFetching}>
          {t("Ask")}
        </button>
      </form>
      {asked && (
        <Loaded read={answer}>
          {(a) => (
            <div className="access-answer" role="status">
              <StatusMark mark={a.allowed ? "done" : "crossed"} tone={a.allowed ? "good" : "bad"}>
                {a.allowed ? t("Yes") : t("No")}
              </StatusMark>
              <p>{a.because}</p>
              {a.taken && <TakenAway taken={a.taken} />}
              <ol className="steps">
                {a.steps.map((s, i) => (
                  <li key={`${i} ${s.reason}`}>
                    <span>{reasons[s.reason]}</span>
                    {s.through && <SubjectName subject={s.through} />}
                    <span className="muted">{levels[s.level]}</span>
                  </li>
                ))}
              </ol>
            </div>
          )}
        </Loaded>
      )}
    </>
  );
}
