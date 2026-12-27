import "./access.css";
import { Bot } from "lucide-react";
import { useState } from "react";
import { Route, Routes, useLocation, useNavigate } from "react-router";
import { useAll } from "../../api/client";
import type { Member } from "../../api/ops.gen";
import { inOrder, number, t } from "../../text";
import {
  Act,
  Avatar,
  EVERYONE,
  FormButton,
  Loaded,
  Notice,
  Page,
  Picker,
  Row,
  Rows,
  Section,
  StatusMark,
  Tabs,
  TextField,
  Time,
  levels,
  subjectFrom,
  useNames,
  useSubjects,
  useTeams,
} from "../../ui";
import { Invite } from "./Invite";
import { OneMember } from "./Member";
import { NewTeam, OneTeam } from "./Teams";
import { roles } from "./roles";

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
