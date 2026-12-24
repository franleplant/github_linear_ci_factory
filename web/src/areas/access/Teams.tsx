import { useState } from "react";
import { useNavigate, useParams } from "react-router";
import { type Refused, useAct, useRead, useStart } from "../../api/client";
import type { VisibilityName } from "../../api/ops.gen";
import { plural, rich, t } from "../../text";
import { FollowGroup, Followed } from "./Following";
import { MoveTeam, TakeOut } from "./Moving";
import {
  Act,
  Avatar,
  FormButton,
  Loaded,
  ObjectPage,
  Picker,
  PlaceAccess,
  Reference,
  RefusalText,
  Row,
  Rows,
  Section,
  SelectField,
  Side,
  SteerButton,
  Steered,
  Tag,
  TextField,
  levels,
  toast,
  useAreas,
  useMembers,
  useTeams,
  visibilities,
} from "../../ui";

const visibilityOptions = (["organization", "private", "public"] as const).map((v) => ({ value: v, name: visibilities[v] }));

export function NewTeam() {
  const go = useNavigate();
  return (
    <FormButton
      op="access.create_team"
      primary
      submit={t("Create team")}
      input={(form) => ({ name: String(form.get("name")), handle: String(form.get("handle")).trim(), visibility: String(form.get("visibility")) as VisibilityName })}
      onDone={(x) => void go(`/members/t/${x.scope.slice("team:".length)}`)}
    >
      <TextField name="name" label={t("Name")} required autoFocus maxLength={100} />
      <TextField name="handle" label={t("Name in addresses")} hint={t("Lower-case letters, digits and dashes, such as core. It cannot be changed.")} required pattern="[a-z][a-z0-9\-]{0,39}" mono />
      <SelectField name="visibility" label={t("Who can read it")} options={visibilityOptions} />
    </FormButton>
  );
}

function AddTo(p: { team: string; inside: string[]; onlyAgents: boolean }) {
  // Can be undone below.
  const add = useAct("access.add_to_team");
  const start = useStart();
  const members = useMembers();
  const [round, setRound] = useState(0);
  const others = [...members.values()].filter((m) => !p.inside.includes(m.id) && (!p.onlyAgents || m.kind === "agent"));
  const added = (member: string) => {
    setRound(round + 1);
    const back = () => start("access.remove_from_team", { team: p.team, member }).catch((e: Refused) => toast({ text: e.refusal.message, problem: true }));
    toast({ text: t("{name} is in the team now", { name: members.get(member)?.name ?? member }), undo: () => void back() });
  };
  return (
    <div>
      <Picker
        key={round}
        label={p.onlyAgents ? t("Add an agent") : t("Add someone")}
        busy={add.isPending}
        options={others.map((m) => ({ value: m.id, name: m.name, ...(m.kind === "agent" ? { note: t("Agent") } : {}) }))}
        onPick={(member) => add.mutate({ team: p.team, member }, { onSuccess: () => added(member) })}
      />
      <RefusalText error={add.error} />
    </div>
  );
}

export function OneTeam() {
  const { handle = "" } = useParams();
  const read = useRead("access.team", { team: handle });
  const members = useMembers();
  const teams = useTeams();
  const parts = useAreas().flatMap((a) => (a.team ? [a.team] : []));
  return (
    <Loaded read={read}>
      {({ place, members: inside, access, can_manage, inside: outer, teams: held, follows }) => (
        <ObjectPage
          subject={`team:${handle}`}
          title={place.name}
          crumbs={[
            { name: t("Members"), to: "/members" },
            { name: t("Teams"), to: "/members/teams" },
          ]}
          facts={
            <>
              {plural(inside.length, { one: "{n} member", other: "{n} members" })}
              {outer && (
                <>
                  {" · "}
                  {rich("Inside {team}", { team: <Reference subject={`team:${outer}`} plain /> })}
                </>
              )}
            </>
          }
          actions={
            <>
              <SteerButton of={place.scope} />
              {can_manage && (
                <>
                  <MoveTeam team={handle} name={place.name} from={outer} />
                  <FollowGroup team={handle} follows={follows?.id} />
                  <FormButton
                    op="access.change_team"
                    editing={place.scope}
                    input={(form) => ({ team: handle, name: String(form.get("name")), visibility: String(form.get("visibility")) as VisibilityName })}
                  >
                    <TextField name="name" label={t("Name")} required autoFocus defaultValue={place.name} maxLength={100} />
                    <SelectField name="visibility" label={t("Who can read it")} options={visibilityOptions} defaultValue={place.visibility} />
                  </FormButton>
                </>
              )}
            </>
          }
          side={
            (access.length > 0 || outer) && (
              <Side title={t("What the team can reach")}>
                <ul className="stacked">
                  {access.map((g) => (
                    <li key={g.scope}>
                      <Reference subject={g.scope} plain /> <span className="muted">{levels[g.level]}</span>
                    </li>
                  ))}
                </ul>
                {outer && <p className="muted">{rich("It also has everything that {team} was given.", { team: <Reference subject={`team:${outer}`} plain /> })}</p>}
              </Side>
            )
          }
        >
          <Steered of={place.scope} />
          <Section title={t("In the team")}>
            {follows && <Followed team={handle} group={follows} manage={can_manage} />}
            <Rows label={t("In the team")}>
              {inside.map((id) => {
                const m = members.get(id);
                const name = m?.name ?? t("Someone");
                return (
                  <Row
                    key={id}
                    to={`/members/m/${id}`}
                    title={name}
                    lead={<Avatar member={m} />}
                    status={m?.kind === "agent" && <Tag>{t("Agent")}</Tag>}
                    actions={can_manage && (!follows || m?.kind === "agent") && <Act op="access.remove_from_team" input={{ team: handle, member: id }} label={t("Remove")} why={(why) => ({ team: handle, member: id, why })} undo={() => ({ op: "access.add_to_team", input: { team: handle, member: id } })} done={t("{name} is out of the team", { name })} />}
                  />
                );
              })}
            </Rows>
            {can_manage && <AddTo team={handle} inside={inside} onlyAgents={!!follows} />}
          </Section>
          {(held.length > 0 || can_manage) && (
            <Section title={t("Teams inside")} actions={can_manage && <MoveTeam into={handle} name={place.name} held={held} />}>
              {held.length === 0 ? (
                <p className="muted">{t("Teams inside this one also have everything it was given.")}</p>
              ) : (
                <Rows label={t("Teams inside")}>
                  {held.map((x) => (
                    <Row key={x} to={`/members/t/${x}`} title={teams.get(x) ?? x} lead={<Avatar member={{ id: x, name: teams.get(x) ?? x, kind: "person" }} />} actions={can_manage && <TakeOut team={x} name={teams.get(x) ?? x} from={place.name} />} />
                  ))}
                </Rows>
              )}
            </Section>
          )}
          {parts.map((Part, i) => (
            <Part key={i} team={place.scope.slice("team:".length)} members={inside} manage={can_manage} />
          ))}
          <PlaceAccess place={place.scope} />
        </ObjectPage>
      )}
    </Loaded>
  );
}
