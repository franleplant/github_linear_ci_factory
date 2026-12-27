// Workflows that come with the product, to add in a few clicks (FAC-20).
import { Plus } from "lucide-react";
import { Link, useNavigate, useSearchParams } from "react-router";
import { useAll, useRead } from "../../api/client";
import type { ReadyMadeAsks, ReadyMadeGroup, ReadyMadeWorkflow, Scope } from "../../api/ops.gen";
import { fromServer, number, t } from "../../text";
import { FormButton, Loaded, Section, SelectField, CheckField } from "../../ui";
import { AreaPage } from "./AreaPage";

const groups: Record<ReadyMadeGroup, string> = {
  code: t("Write code"),
  review: t("Review and prove"),
  tickets: t("Plan and keep track"),
  upkeep: t("Keep things current"),
  operations: t("When something breaks"),
};
const order = Object.keys(groups) as ReadyMadeGroup[];
const here = Intl.DateTimeFormat().resolvedOptions().timeZone;

/** `begun` comes from First steps: the form is open, and one goes back there afterwards. */
function Add(p: { r: ReadyMadeWorkflow; begun: boolean }) {
  const go = useNavigate();
  const { r } = p;
  const asks = (what: ReadyMadeAsks) => r.asks.includes(what);
  const teams = useAll("access.teams", {}).data?.items ?? [];
  const repos = useAll("code.repositories", {}).data?.items ?? [];
  const channels = useAll("chat.channels", {}).data?.items ?? [];
  return (
    <FormButton
      op="agents.add_ready_made"
      label={t("Add {name}", { name: fromServer(r.name) })}
      short={t("Add")}
      begun={p.begun}
      submit={t("Add")}
      icon={<Plus aria-hidden="true" />}
      input={(form) => {
        const place = (name: ReadyMadeAsks) => (asks(name) ? { [name]: String(form.get(name)) as Scope } : {});
        return { ready_made: r.id, zone: here, turn_on: form.get("turn_on") === "on", ...place("team"), ...place("repo"), ...place("channel") };
      }}
      onDone={(x) => void go(p.begun ? "/start" : `/workflows/w/${x.workflow.id}/text`)}
    >
      {asks("team") && <SelectField name="team" label={t("Team")} options={teams.map((x) => ({ value: x.scope, name: x.name }))} />}
      {asks("repo") && <SelectField name="repo" label={t("Repository")} options={repos.map((x) => ({ value: `repo:${x.id}`, name: x.name }))} />}
      {asks("channel") && <SelectField name="channel" label={t("Channel")} options={channels.map((x) => ({ value: `channel:${x.id}`, name: x.name }))} />}
      <CheckField name="turn_on" label={t("Turn it on now")} defaultChecked={p.begun} hint={t("If not, you can look at it and change it first.")} />
    </FormButton>
  );
}

export function Ready() {
  const read = useRead("agents.ready_made", {});
  const [params] = useSearchParams();
  return (
    <AreaPage
      at="/agents/ready"
      actions={
        <Link to="/workflows/new" className="button">
          <Plus aria-hidden="true" />
          {t("New workflow")}
        </Link>
      }
    >
      <p className="muted">{t("Each of these is an ordinary workflow with ordinary agents. Once added, they are yours to change.")}</p>
      <Loaded read={read}>
        {(x) =>
          order.map((group) => {
            const items = x.items.filter((r) => r.group === group);
            return (
              items.length > 0 && (
                <Section key={group} title={groups[group]}>
                  <ul className="ready">
                    {items.map((r) => (
                      <li key={r.id}>
                        <h3>{fromServer(r.name)}</h3>
                        <p>{fromServer(r.about)}</p>
                        <p className="small muted">{r.agents.map((a) => (a.dollars != null ? t("{agent}, at most {amount} each time", { agent: a.name, amount: number(a.dollars, { style: "currency", currency: "USD" }) }) : a.name)).join(", ")}</p>
                        <Add r={r} begun={params.get("add") === r.id} />
                      </li>
                    ))}
                  </ul>
                </Section>
              )
            );
          })
        }
      </Loaded>
    </AreaPage>
  );
}
