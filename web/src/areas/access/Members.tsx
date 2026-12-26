import "./access.css";
import { Bot, UserPlus } from "lucide-react";
import { useState } from "react";
import { Route, Routes, useLocation, useNavigate } from "react-router";
import { org, useAll } from "../../api/client";
import type { LevelName, Member, RoleName } from "../../api/ops.gen";
import { inOrder, number, t } from "../../text";
import {
  Act,
  Avatar,
  Copyable,
  Dialog,
  EVERYONE,
  FormButton,
  Loaded,
  Notice,
  Page,
  Picker,
  Row,
  Rows,
  Section,
  SelectField,
  StatusMark,
  Tabs,
  TextField,
  Time,
  levelOptions,
  levels,
  longSecret,
  subjectFrom,
  useNames,
  useSecret,
  useSubjects,
  useTeams,
} from "../../ui";
import { OneMember } from "./Member";
import { NewTeam, OneTeam } from "./Teams";

export const roles: Record<RoleName, string> = {
  owner: t("Owner"),
  admin: t("Administrator"),
  member: t("Member"),
  guest: t("Guest"),
  outsider: t("Outsider"),
};
export const roleOptions = (["member", "guest", "admin", "owner"] as const).map((r) => ({ value: r, name: roles[r] }));

/** Who answers for an agent, or what a person is here. */
export function useStanding(): (m: Member) => string {
  const name = useNames();
  const teams = useTeams();
  return (m) => {
    if (m.kind === "person") return roles[m.role];
    if (!m.sponsor) return t("Nobody answers for it, so it can do nothing");
    if ("member" in m.sponsor) return t("{name} answers for it", { name: name(m.sponsor.member) });
    return t("The {team} team answers for it", { team: teams.get(m.sponsor.team) ?? m.sponsor.team });
  };
}

function AddAgent() {
  const go = useNavigate();
  const sponsors = useSubjects({ agents: false });
  return (
    <FormButton
      op="access.add_member"
      label={t("Add agent")}
      icon={<Bot aria-hidden="true" />}
      input={(form) => ({ name: String(form.get("name")), kind: "agent", about: String(form.get("about")), sponsor: form.get("sponsor") ? subjectFrom(String(form.get("sponsor"))) : null })}
      onDone={(m) => void go(`/members/m/${m.id}`)}
    >
      <TextField name="name" label={t("Name")} required autoFocus maxLength={100} />
      <TextField name="about" label={t("What it is for")} rows={3} />
      <Picker name="sponsor" label={t("Sponsor")} options={sponsors} placeholder={t("You. Or find someone else, or a team")} />
      <p className="hint">{t("They answer for what the agent does, and it can never do more than they can.")}</p>
    </FormButton>
  );
}

function Invite() {
  const teams = useTeams();
  const { secret, hash, next } = useSecret(longSecret);
  const [link, setLink] = useState("");
  const [how, setHow] = useState("email");
  return (
    <>
      <FormButton
        op="access.invite"
        label={t("Invite someone")}
        primary
        icon={<UserPlus aria-hidden="true" />}
        submit={how === "email" ? t("Send invitation") : t("Create link")}
        input={(form) => {
          const team = String(form.get("team"));
          return {
            ...(how === "email" ? { email: String(form.get("email")).trim() } : { hash }),
            role: String(form.get("role")) as RoleName,
            ...(team ? { place: `team:${team}`, level: String(form.get("level")) as LevelName } : {}),
          };
        }}
        onDone={(v) => {
          if (!v.hash) return;
          setLink(`${location.origin}/join/${org()}#${secret}`);
          next();
        }}
      >
        <fieldset className="choices">
          <legend>{t("How they get it")}</legend>
          {[
            ["email", t("By email")],
            ["link", t("A link you pass on")],
          ].map(([value, name]) => (
            <label key={value}>
              <input type="radio" name="how" checked={how === value} onChange={() => setHow(value ?? "email")} />
              {name}
            </label>
          ))}
        </fieldset>
        {how === "email" ? (
          <TextField name="email" label={t("Email address")} hint={t("Only whoever has this address can accept.")} type="email" required autoFocus />
        ) : (
          <p className="hint">{t("Whoever has the link can join, until it is used once or a week has passed. Pass it on in private.")}</p>
        )}
        <SelectField name="role" label={t("Role")} hint={t("A guest sees only what they are invited to.")} options={roleOptions} />
        <SelectField name="team" label={t("Give access to a team")} options={[{ value: "", name: t("None for now") }, ...[...teams].map(([value, name]) => ({ value, name }))]} />
        <SelectField name="level" label={t("What they can do there")} options={levelOptions()} defaultValue="write" />
      </FormButton>
      <Dialog open={link !== ""} label={t("Your invitation link")} onClose={() => setLink("")}>
        <div className="dialog-body">
          <Copyable label={t("Link")} hint={t("It is not shown again. If it gets lost, withdraw the invitation and make another.")} value={link} />
        </div>
      </Dialog>
    </>
  );
}

function List() {
  const at = useLocation().pathname.replace(/\/$/, "");
  return (
    <Page
      title={t("Members")}
      actions={
        at === "/members/teams" ? (
          <NewTeam />
        ) : (
          <>
            <AddAgent />
            <Invite />
          </>
        )
      }
      tabs={
        <Tabs
          label={t("Which members")}
          at={at}
          tabs={[
            { to: "/members", name: t("Everyone") },
            { to: "/members/teams", name: t("Teams") },
            { to: "/members/invitations", name: t("Invitations") },
          ]}
        />
      }
    >
      {at === "/members/teams" ? <Teams /> : at === "/members/invitations" ? <Invitations /> : <Everyone />}
    </Page>
  );
}

/** So many can be looked through without a search. */
const MANY = 20;

function Everyone() {
  const members = useAll("access.members", EVERYONE);
  const about = useStanding();
  const [words, setWords] = useState("");
  const order = (m: Member) => ["owner", "admin", "member", "guest"].indexOf(m.role);
  const fits = (m: Member) => {
    const text = `${m.name} ${about(m)}`.toLowerCase();
    return words.toLowerCase().split(/\s+/).every((w) => text.includes(w));
  };
  return (
    <Loaded read={members}>
      {(page) => {
        const found = page.items.filter(fits);
        const people = found.filter((m) => m.kind === "person").toSorted((a, b) => order(a) - order(b) || inOrder(a.name, b.name));
        const agents = found.filter((m) => m.kind === "agent").toSorted((a, b) => inOrder(a.name, b.name));
        return (
          <>
            {page.items.length > MANY && <TextField type="search" name="words" label={t("Find a member")} placeholder={t("Name, role or who answers for it")} onChange={setWords} />}
            {found.length === 0 && (
              <p className="muted" role="status">
                {t("No member fits. Try fewer or other words.")}
              </p>
            )}
            {[
              { name: t("People"), all: people },
              { name: t("Agents"), all: agents },
            ].map(
              (g) =>
                g.all.length > 0 && (
                  <Section key={`${g.name} ${words !== ""}`} title={g.name} note={number(g.all.length)} folded={g.all === agents && people.length > 0 && words === "" && agents.length > MANY}>
                    <Rows label={g.name}>
                      {g.all.map((m) => (
                        <Row key={m.id} to={`/members/m/${m.id}`} lead={<Avatar member={m} />} title={m.name} meta={about(m)} />
                      ))}
                    </Rows>
                  </Section>
                ),
            )}
          </>
        );
      }}
    </Loaded>
  );
}

const reach = { public: t("Public"), organization: t("Organization"), private: t("Private"), sealed: t("Private") };
function Teams() {
  const teams = useAll("access.teams", {});
  return (
    <Loaded
      read={teams}
      empty={(v) =>
        v.items.length === 0 && (
          <Notice title={t("No team yet")}>
            <p>{t("Work belongs to a team, and access is easiest to give to one. Create the first.")}</p>
          </Notice>
        )
      }
    >
      {(page) => (
        <Rows label={t("Teams")}>
          {page.items.map((x) => {
            const handle = x.scope.slice("team:".length);
            return <Row key={x.scope} to={`/members/t/${handle}`} title={x.name} meta={reach[x.visibility]} />;
          })}
        </Rows>
      )}
    </Loaded>
  );
}

function Invitations() {
  const open = useAll("access.invitations", {});
  const teams = useTeams();
  return (
    <Loaded
      read={open}
      empty={(v) =>
        v.items.length === 0 && (
          <Notice title={t("No open invitations")}>
            <p>{t("People you invite are listed here until they join. You can take an invitation back at any time.")}</p>
          </Notice>
        )
      }
    >
      {(page) => (
        <Rows label={t("Invitations")}>
          {page.items.map((v) => (
            <Row
              key={v.id}
              title={v.email ?? t("Whoever has the link")}
              meta={
                <>
                  {roles[v.role]}
                  {v.place && <> · {t("{place}: {level}", { place: teams.get(v.place.slice("team:".length)) ?? v.place, level: levels[v.level] })}</>}
                </>
              }
              status={
                <StatusMark mark="paused" tone="wait">
                  {t("Closes")} <Time at={v.expires} />
                </StatusMark>
              }
              actions={<Act op="access.withdraw_invitation" input={{ invitation: v.id }} label={t("Withdraw")} />}
            />
          ))}
        </Rows>
      )}
    </Loaded>
  );
}

export function Members() {
  return (
    <Routes>
      <Route path="m/:id" element={<OneMember />} />
      <Route path="t/:handle" element={<OneTeam />} />
      <Route path="*" element={<List />} />
    </Routes>
  );
}
