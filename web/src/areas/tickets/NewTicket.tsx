// Adding a ticket, from a team's list or from the page of the project that it is for.
import { Plus } from "lucide-react";
import { useState } from "react";
import { useNavigate } from "react-router";
import { t } from "../../text";
import { useAll } from "../../api/client";
import { FormButton, Picker, SelectField, prefs, toast, useMembers, yoursFirst } from "../../ui";
import { TicketFields, fieldsOf } from "./fields";
import { useFlow } from "./state";

export type InTeam = { value: string; name: string };
export function NewTicket(p: { team: string; /** To choose from, if not all of them. */ teams?: InTeam[]; project?: string; /** An agent that begins as soon as it is given one. */ to?: string; primary?: boolean; /** In the words of someone who does not know tickets yet. */ asks?: boolean; /** From any other page, which someone goes on with afterwards. */ stay?: boolean }) {
  const go = useNavigate();
  const [chosen, setChosen] = useState(p.team);
  const flow = useFlow(chosen);
  const known = useAll("access.teams", {}).data?.items ?? [];
  const members = [...useMembers().values()].filter((m) => m.active);
  const teams = p.teams ?? yoursFirst(known).map((x) => ({ value: x.scope.slice("team:".length), name: x.name }));
  return (
    <FormButton
      op="tickets.create"
      primary={p.primary ?? false}
      {...(p.to ? { label: t("Write a ticket for it") } : p.asks ? { label: t("Ask for something") } : {})}
      icon={<Plus aria-hidden="true" />}
      about={p.project ?? "new"}
      submit={t("Create ticket")}
      input={(form) => ({ team: chosen, ...(p.project ? { project: p.project } : {}), ...(form.get("assignee") ? { assignee: String(form.get("assignee")) } : {}), ...fieldsOf(form, flow) })}
      onDone={(x) => (p.stay ? toast({ text: t("Made: {title}", { title: x.title }), to: `/tickets/t/${x.id}` }) : void go(`/tickets/t/${x.id}`))}
    >
      {teams.length > 1 && <SelectField name="team" label={t("Team")} options={teams} defaultValue={chosen} onChange={setChosen} />}
      <TicketFields key={chosen} flow={flow} brief={p.asks ?? false} />
      {p.to ? <input type="hidden" name="assignee" value={p.to} /> : <Picker name="assignee" label={t("Assign to")} placeholder={t("Nobody yet")} options={members.map((m) => ({ value: m.id, name: m.name, ...(m.kind === "agent" ? { note: t("Agent") } : {}) }))} />}
      {p.asks && <p className="hint">{t("A person or an agent. With nobody, it waits in the list of the team until someone takes it.")}</p>}
    </FormButton>
  );
}

/** The team that Tickets opens on, unless someone chooses another. */
export function NewTicketHere() {
  const all = useAll("access.teams", {}).data?.items.map((x) => ({ ...x, id: x.scope.slice("team:".length) }));
  const team = all?.find((x) => x.id === prefs().team) ?? yoursFirst(all ?? [])[0];
  return team ? <NewTicket team={team.id} stay /> : null;
}
