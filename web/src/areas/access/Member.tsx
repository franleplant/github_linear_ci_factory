import { History, ImagePlus } from "lucide-react";
import { useRef, useState } from "react";
import { Link, Navigate, useNavigate, useParams } from "react-router";
import { useAct, useAll, useRead } from "../../api/client";
import type { LevelName, Member, Ops, RoleName } from "../../api/ops.gen";
import { inOrder, number, plural, t } from "../../text";
import {
  Act,
  Avatar,
  By,
  Facts,
  FormButton,
  Loaded,
  MessageButton,
  ObjectPage,
  Picker,
  RefusalText,
  Row,
  Rows,
  Said,
  Section,
  SelectField,
  Side,
  StatusMark,
  Tag,
  TakenAway,
  TextField,
  Time,
  levels,
  subjectFrom,
  useCameNear,
  useGlance,
  useKind,
  useSubjects,
  useTeams,
} from "../../ui";
import { Explain } from "./Explain";
import { roleOptions, roles } from "./roles";
import { Tokens } from "./Tokens";

/** A picture as small as it is shown, so that it is quick to load wherever the member appears. */
async function small(file: File): Promise<string> {
  const image = await createImageBitmap(file);
  const side = Math.min(image.width, image.height);
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = 128;
  canvas.getContext("2d")?.drawImage(image, (image.width - side) / 2, (image.height - side) / 2, side, side, 0, 0, 128, 128);
  return canvas.toDataURL("image/png");
}

function PictureField(p: { member: Member }) {
  const set = useAct("access.set_profile");
  const [problem, setProblem] = useState("");
  const send = (picture: string) => set.mutate({ member: p.member.id, picture });
  return (
    <div className="picture-field">
      <Avatar member={p.member} large />
      <label className="button">
        <ImagePlus aria-hidden="true" />
        {t("Choose a picture")}
        <input
          type="file"
          className="unseen"
          accept="image/*"
          onChange={(e) => {
            const file = e.target.files?.[0];
            setProblem("");
            if (file) small(file).then(send, () => setProblem(t("This file is not a picture that your browser can read.")));
          }}
        />
      </label>
      <button type="button" className="button quiet" onClick={() => send("")}>
        {t("Remove picture")}
      </button>
      {problem && <p className="refusal">{problem}</p>}
      <RefusalText error={set.error} />
    </div>
  );
}

export function EditProfile(p: { member: Member; about: string; pictureOnly?: boolean }) {
  const m = p.member;
  const agent = m.kind === "agent";
  return (
    <FormButton
      op="access.set_profile"
      editing={`member:${m.id}`}
      {...(p.pictureOnly && { label: t("Change picture") })}
      submit={t("Save")}
      input={(form) => ({ member: m.id, ...(p.pictureOnly ? {} : { name: String(form.get("name")), about: String(form.get("about")) }) })}
    >
      <PictureField member={m} />
      {!p.pictureOnly && (
        <>
          <TextField name="name" label={t("Name")} required autoFocus defaultValue={m.name} maxLength={100} />
          <TextField name="about" label={agent ? t("What it is for") : t("About you")} rows={4} defaultValue={p.about} />
        </>
      )}
    </FormButton>
  );
}

export function ChangeSponsor(p: { agent: string }) {
  const subjects = useSubjects({ agents: false });
  return (
    <FormButton op="access.set_sponsor" editing={`member:${p.agent}`} label={t("Change who answers for it")} input={(form) => ({ agent: p.agent, sponsor: form.get("sponsor") ? subjectFrom(String(form.get("sponsor"))) : null })}>
      <Picker name="sponsor" label={t("Sponsor")} options={subjects} placeholder={t("You. Or find someone else, or a team")} />
      <p className="hint">{t("From now on the agent can do what they can, and no more.")}</p>
    </FormButton>
  );
}

/** Who answers from now on for all agents of someone who leaves, or has left. */
function HandOver(p: { from: Member; agents: number }) {
  const subjects = useSubjects({ agents: false }).filter((s) => s.value !== `member:${p.from.id}`);
  return (
    <FormButton op="access.hand_over" submit={t("Hand over")} input={(form) => ({ from: p.from.id, to: subjectFrom(String(form.get("to"))) })}>
      <Picker name="to" label={t("Who answers for them from now on")} options={subjects} required />
      <p className="hint">{plural(p.agents, { one: "{n} agent can then do what that person or team can, and no more.", other: "{n} agents can then do what that person or team can, and no more." })}</p>
    </FormButton>
  );
}
/** Their workflows stop when they leave, because nobody is accountable for what those do. */
function Left(p: { member: Member }) {
  const owned = useAll("workflows.list", { owner: p.member.id }).data?.items ?? [];
  if (owned.length === 0) return null;
  return (
    <Section title={t("Workflows that stopped with them")} actions={<Act op="workflows.take_over_all" input={{ owner: p.member.id }} label={t("Take over all")} done={t("You answer for them now. Those that you may not take over are still listed.")} />}>
      <Rows label={t("Workflows that stopped with them")}>
        {owned.map((w) => (
          <Row key={w.id} to={`/workflows/w/${w.id}`} title={w.name} />
        ))}
      </Rows>
    </Section>
  );
}
/** So that nobody finds out later that all the work of someone's agents stopped with them. */
function Remove(p: { member: Member; agents: number; onDone: (stay: boolean) => void }) {
  const { member: m, agents: n } = p;
  const flows = useAll("workflows.list", { owner: m.id }).data?.items.length ?? 0;
  const subjects = useSubjects({ agents: false }).filter((s) => s.value !== `member:${m.id}`);
  return (
    <Act
      op="access.remove_member"
      input={{ member: m.id }}
      label={t("Remove from organization")}
      asks={t("{name} loses all access at once, also through programs. What they made stays. To have them back, invite them again.", { name: m.name })}
      fields={
        <>
          {flows > 0 && <p>{plural(flows, { one: "{n} workflow of theirs stops too. Whoever manages it can take it over, on their page here.", other: "{n} workflows of theirs stop too. Whoever manages them can take them over, on their page here." })}</p>}
          {n > 0 && (
          <>
            <p>{plural(n, { one: "{name} answers for {n} agent. It stops, unless someone else answers for it from now on.", other: "{name} answers for {n} agents. They stop, unless someone else answers for them from now on." }, { name: m.name })}</p>
            <Picker name="to" label={t("Who answers for them from now on")} placeholder={t("Nobody yet")} options={subjects} />
          </>
          )}
        </>
      }
      why={(why, field) => ({ member: m.id, why, ...(field("to") ? { agents_to: subjectFrom(field("to")) } : {}) })}
      // Their workflows are taken over from the same page.
      onDone={() => p.onDone(flows > 0)}
    />
  );
}

/** A place they were given access to, by its name if you can see it. */
function Reached(p: { place: string; level: string; given: React.ReactNode }) {
  const { kind } = useKind(p.place);
  // Whoever began many repositories has as many of these, so each is asked for once it comes near the screen.
  const line = useRef<HTMLSpanElement>(null);
  const { data } = useGlance(p.place, useCameNear(line, true));
  // Not every place has a page of its own.
  return <Row title={data?.title ?? p.place} {...(kind ? { to: `/at/${p.place}` } : {})} meta={<><span ref={line} />{p.level}{p.given}</>} />;
}

/** The teams someone is in, and the places they were given access to. */
export function TeamsAndAccess(p: { of: Ops["access.member"]["output"] }) {
  const teams = useTeams();
  const { member: m, teams: inside, access } = p.of;
  const level = (x: LevelName) => levels[m.role === "guest" && x === "manage" ? "write" : x];
  // Whoever wonders why someone can do something asks next who let them.
  const given = (place: string) => {
    const g = p.of.given?.find((x) => x.place === place);
    return g && <span className="given-by"> <By of={g.by} /> <Time at={g.at} /></span>;
  };
  if (inside.length + access.length === 0) return <p className="muted">{t("Nothing of their own, beyond what their role gives them.")}</p>;
  return (
    <Rows label={t("Teams and access")}>
      {inside.map((x) => {
        const own = access.find((g) => g.scope === `team:${x}`);
        return <Row key={x} to={`/members/t/${x}`} title={teams.get(x) ?? x} meta={<>{[t("In the team"), own && level(own.level)].filter(Boolean).join(" · ")}{given(`team:${x}`)}</>} />;
      })}
      {access
        .filter((g) => !inside.some((x) => g.scope === `team:${x}`))
        .map((g) => (
          <Reached key={g.scope} place={g.scope} level={level(g.level)} given={given(g.scope)} />
        ))}
    </Rows>
  );
}

/** More agents than this are a list that few want to read. */
const MANY = 5;

export function OneMember() {
  const { id = "" } = useParams();
  const go = useNavigate();
  const read = useRead("access.member", { member: id });
  const me = useRead("access.me", {});
  return (
    <Loaded read={read}>
      {(x) => {
        const { member: m, about, taken, teams: inside, access, sponsors: all, can } = x;
        const sponsors = all.filter((a) => a.active);
        const mine = me.data?.id === m.id;
        // An agent has one page, with what it does and what it may do.
        if (m.kind === "agent") return <Navigate to={`/agents/a/${m.id}`} replace />;
        const profile = can.edit && <EditProfile member={m} about={about} />;
        return (
          <ObjectPage
            subject={`member:${m.id}`}
            title={m.name}
            crumbs={[{ name: t("Members"), to: "/members" }]}
            status={
              !m.active ? (
                <StatusMark mark="crossed">{t("Left")}</StatusMark>
              ) : (
                <StatusMark mark="done" tone="good">
                  {t("Active")}
                </StatusMark>
              )
            }
            facts={mine && <Tag tone="active">{t("You")}</Tag>}
            actions={
              mine ? profile : m.active && <MessageButton to={m.id} name={m.name} />
            }
            more={
              <>
                <Link className="button" to={`/activity/by/${m.id}`}>
                  <History aria-hidden="true" />
                  {mine ? t("What you did") : t("What they did")}
                </Link>
                {!mine && profile}
                {can.remove &&
                  (mine ? (
                    <Act op="access.remove_member" input={{ member: m.id }} label={t("Leave organization")} onDone={() => location.reload()} />
                  ) : (
                    <Remove member={m} agents={sponsors.length} onDone={(stay) => void (stay || go("/members"))} />
                  ))}
                {can.change_role && (
                  <FormButton op="access.set_role" editing={`member:${m.id}`} input={(form) => ({ member: m.id, role: String(form.get("role")) as RoleName, why: String(form.get("why")) })}>
                    <SelectField name="role" label={t("Role")} options={roleOptions} defaultValue={m.role} />
                    <TextField name="why" label={t("Why")} tell={t("If they can do less with it, they are shown this and your name.")} maxLength={500} />
                  </FormButton>
                )}
              </>
            }
            side={
              <Side title={t("Details")}>
                <Facts facts={[[t("Role"), roles[m.role]]]} />
              </Side>
            }
          >
            {taken && <TakenAway taken={taken} />}
            {about ? <Said text={about} /> : <p className="muted">{t("No description.")}</p>}
            <Section title={t("Teams and access")} folded note={number(inside.length + access.length)}>
              <TeamsAndAccess of={x} />
            </Section>
            {!m.active && <Left member={m} />}
            {sponsors.length > 0 && (
              <Section
                title={t("Answers for")}
                folded={m.active && sponsors.length > MANY}
                note={m.active && sponsors.length > MANY && plural(sponsors.length, { one: "{n} agent", other: "{n} agents" })}
                actions={(can.change_role || !m.active) && <HandOver from={m} agents={sponsors.length} />}
              >
                <Rows label={t("Answers for")}>
                  {sponsors.toSorted((a, b) => inOrder(a.name, b.name)).map((a) => (
                    <Row key={a.id} to={`/agents/a/${a.id}`} lead={<Avatar member={a} />} title={a.name} status={<Tag>{t("Agent")}</Tag>} />
                  ))}
                </Rows>
              </Section>
            )}
            {m.active && <Tokens member={m.id} />}
            {m.active && (
              <Section title={t("Can they do this, and why?")} folded>
                <Explain member={m.id} />
              </Section>
            )}
          </ObjectPage>
        );
      }}
    </Loaded>
  );
}
