// What stands against giving a ticket to an agent, before anyone does, each with the one step that settles it
// (FAC-21, TKT-25). Where nothing does, nothing is shown.
import { useRead } from "../../api/client";
import type { Ops } from "../../api/ops.gen";
import { list, rich, t } from "../../text";
import { Act, FormButton, Reference, SelectField, TextField, Who, useMembers } from "../../ui";
import { CanButPaused } from "../agents/Pause";
import { SayWhoCan } from "../agents/Skills";

type Before = Ops["tickets.before_giving"]["output"];

/** Whoever may manage the repository lets one of them change it, not only for this ticket. Anyone else reads who can. */
function LetChange(p: { repo: string; agents: Before["agents"] }) {
  const names = useMembers();
  const all = p.agents.filter((a) => a.repositories?.includes(p.repo)).map((a) => ({ value: a.agent, name: names.get(a.agent)?.name ?? a.agent }));
  return (
    <FormButton
      op="access.give"
      label={t("Let one change it")}
      submit={t("Give access")}
      input={(form) => ({ place: `repo:${p.repo}` as const, to: { member: String(form.get("agent")) }, level: "write" })}
    >
      <SelectField name="agent" label={t("Which agent may change it")} options={all} />
      <p className="muted">{t("It can then change this repository for any work that it gets.")}</p>
    </FormButton>
  );
}

export function BeforeGiving(p: { ticket: string }) {
  const x = useRead("tickets.before_giving", { ticket: p.ticket }).data;
  // Where no agent takes tickets, nobody is about to give it to one.
  const paused = x?.paused ?? [];
  if (!x || x.agents.length + paused.length === 0) return null;
  const same = x.same_as;
  // One that can do it and only has to go on is nearer than teaching or letting in another.
  const nobody = paused.length > 0 ? undefined : x.nobody;
  const needs = nobody?.needs ?? [];
  const repositories = nobody?.repositories ?? [];
  // Each lacks something else.
  const mixed = nobody && needs.length + repositories.length === 0;
  if (!x.only_title && !same && !x.same_unseen && !nobody && paused.length === 0) return null;
  return (
    <ul className="before-giving" aria-label={t("Before you give it")}>
      {same && (
        <li className="before-same">
          <p>
            {same.with ? rich("Seems to ask for the same as one that {who} has:", { who: <Who key="who" id={same.with} /> }) : t("Seems to ask for the same as another one here:")} <Reference subject={`ticket:${same.ticket}`} plain />
          </p>
          <Act op="tickets.link" input={{ ticket: p.ticket, kind: "duplicate_of", other: same.ticket }} label={t("It is the same, so close this")} />
          <Act op="tickets.link" input={{ ticket: p.ticket, kind: "related_to", other: same.ticket }} label={t("Both are needed")} />
        </li>
      )}
      {x.same_unseen && (
        <li>
          <p>{t("Someone has a ticket that seems to ask for the same, in a place that you cannot see.")}</p>
        </li>
      )}
      {x.only_title && (
        <li>
          <p>{t("It is only a title, so an agent has to guess what you mean.")}</p>
          <FormButton op="tickets.update" label={t("Say what should be done")} submit={t("Save")} editing={`ticket:${p.ticket}`} input={(form) => ({ ticket: p.ticket, description: String(form.get("description")).trim() })}>
            <TextField name="description" label={t("What should be done")} required autoFocus rows={5} />
          </FormButton>
        </li>
      )}
      {paused.slice(0, 3).map((a) => (
        <li key={a}>
          <CanButPaused agent={a} />
        </li>
      ))}
      {needs.length > 0 && (
        <li>
          <p>{rich("No agent here is said to be able to do this: {skills}", { skills: <bdi key="skills">{list(needs)}</bdi> })}</p>
          <SayWhoCan needs={needs} who={x.agents} />
        </li>
      )}
      {repositories.map((r) => (
        <li key={r}>
          <p>{rich("No agent here can change {repository}", { repository: <Reference key="repository" subject={`repo:${r}`} plain /> })}</p>
          <LetChange repo={r} agents={x.agents} />
        </li>
      ))}
      {mixed && (
        <li>
          <p>{t("No agent here can do all of it. What each lacks is beside its name.")}</p>
        </li>
      )}
    </ul>
  );
}
