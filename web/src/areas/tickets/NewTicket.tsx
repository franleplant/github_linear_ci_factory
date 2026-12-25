// Adding a ticket, from a team's list or from the page of the project that it is for.
import { Plus } from "lucide-react";
import { useState } from "react";
import { useNavigate } from "react-router";
import { t } from "../../text";
import { FormButton, SelectField } from "../../ui";
import { TicketFields, fieldsOf } from "./fields";
import { useFlow } from "./state";

export type InTeam = { value: string; name: string };
export function NewTicket(p: { team: string; /** To choose from, where the place does not say. */ teams?: InTeam[]; project?: string; primary?: boolean }) {
  const go = useNavigate();
  const [chosen, setChosen] = useState(p.team);
  const flow = useFlow(chosen);
  return (
    <FormButton
      op="tickets.create"
      primary={p.primary ?? false}
      icon={<Plus aria-hidden="true" />}
      submit={t("Create ticket")}
      input={(form) => ({ team: chosen, ...(p.project ? { project: p.project } : {}), ...fieldsOf(form, flow) })}
      onDone={(x) => void go(`/tickets/t/${x.id}`)}
    >
      {p.teams && p.teams.length > 1 && <SelectField name="team" label={t("Team")} options={p.teams} defaultValue={chosen} onChange={setChosen} />}
      <TicketFields key={chosen} flow={flow} />
    </FormButton>
  );
}
