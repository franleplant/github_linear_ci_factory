// The page of one agent. The list of all of them is in `Roster.tsx`.
import { Pause, Pencil } from "lucide-react";
import { useState } from "react";
import { Link, useNavigate, useParams } from "react-router";
import { useRead } from "../../api/client";
import type { AgentDefinition, Member, Ops, Scope } from "../../api/ops.gen";
import { fromServer, plural, rich, t } from "../../text";
import { Act, By, Facts, FormButton, Loaded, MessageButton, Notice, ObjectPage, Part, Questions, Row, Rows, Said, Section, SelectField, Side, StatusMark, SteerButton, Steered, Tag, TakenAway, TextField, Time, Who, useNames, usePlaces, useTeams } from "../../ui";
import { Explain } from "../access/Explain";
import { ChangeSponsor, EditProfile, TeamsAndAccess } from "../access/Member";
import { Tokens } from "../access/Tokens";
import "../access/access.css";
import { DoingNow, WorkOf } from "./AtWork";
import { WhyWithout } from "./Free";
import { Comparisons } from "./Compare";
import { effortNames } from "./Editor";
import { FlagsOf } from "./Flags";
import { Improve } from "./Improve";
import { CorrectionsOf } from "./Corrections";
import { AllOfIt, Lately, Tally } from "./Lately";
import { Memory } from "./Memory";
import { Freedom, FreedomWarns } from "./Freedom";
import { Quality } from "./Quality";
import { Retire, WhyRetired } from "./Retire";
import { AsksInShort, Steps } from "./Steps";
import { toolName } from "./tools";

type AgentPage = Ops["agents.get"]["output"];
type Known = Ops["access.member"]["output"];

/** For whom it works, beside its state. What it does is theirs to answer for. */
function For(p: { member: Member }) {
  const teams = useTeams();
  const s = p.member.sponsor;
  if (!s) return <Tag tone="wait">{t("Nobody answers for it")}</Tag>;
  return (
    <span className="small muted">
      {rich("Works for {who}", { who: "member" in s ? <Who key="who" id={s.member} /> : <Link key="who" to={`/members/t/${s.team}`}>{t("{name} team", { name: teams.get(s.team) ?? s.team })}</Link> })}
    </span>
  );
}

/** What a place is called, by its scope. */
function usePlaceName(): (s: Scope) => string {
  const known = usePlaces();
  return (s) => (s === "org" ? t("The organization") : (known.find((x) => x.value === s)?.name ?? s.slice(s.indexOf(":") + 1)));
}
/** Everything about what it may do in one place: what it may use, where, what without a person, and why. */
function May(p: { d: AgentDefinition | undefined; who: Known | undefined; agent: string }) {
  const { d, who } = p;
  const tools = d?.tools ?? [];
  return (
    <Section title={t("What it may do")} folded note={<><AsksInShort agent={p.agent} /> <FreedomWarns agent={p.agent} /></>}>
      <Steps agent={p.agent} />
      <h3>{t("What it can use")}</h3>
      {!d ? (
        <p>{t("Plumbline does not run this agent. It works in its own program, joins with an access token, and can only do what it was given access to.")}</p>
      ) : tools.length === 0 ? (
        <p className="muted">{t("It can use nothing in Plumbline. It only answers with what it was given.")}</p>
      ) : (
        <ul className="may">
          {tools.map((x) => (
            <li key={x}>{toolName(x)}</li>
          ))}
        </ul>
      )}
      {who && <TeamsAndAccess of={who} />}
      {d && <p className="small muted">{t("In a workflow it is also held to what the workflow, whoever owns that, and whoever asked for the work can do.")}</p>}
      <Part title={t("How its work turned out")} now={t("Its record")}>
        <Freedom agent={p.agent} />
      </Part>
      {who?.member.active && (
        <>
          <h3>{t("Can it do this, and why?")}</h3>
          <Explain member={p.agent} />
        </>
      )}
    </Section>
  );
}

const placesOf = (d: AgentDefinition): Scope[] => [...new Set([...(d.may?.manage ?? []), ...(d.may?.write ?? []), ...(d.may?.read ?? [])])];

/** Work for it alone, without a workflow around it. */
function Assign(p: { agent: string; d: AgentDefinition }) {
  const go = useNavigate();
  const placeName = usePlaceName();
  const places = placesOf(p.d);
  if (places.length === 0) return null;
  const options = places.map((s) => ({ value: s, name: placeName(s) }));
  return (
    <FormButton
      op="agents.assign"
      label={t("Assign a task")}
      primary
      submit={t("Start")}
      input={(form) => ({ agent: p.agent, task: String(form.get("task")), place: String(form.get("place")) as Scope, ...(form.get("dollars") ? { dollars: Number(form.get("dollars")) } : {}) })}
      onDone={(run) => void go(`/agents/run/${run.id}`)}
    >
      <TextField name="task" label={t("What should it do?")} hint={t("It works on its own and reports back, so say everything it needs to know.")} rows={5} required autoFocus />
      <SelectField name="place" label={t("For")} options={options} />
      <TextField name="dollars" type="number" label={t("The most it may cost, in dollars")} hint={t("What the agent allows, if left empty.")} />
    </FormButton>
  );
}

/** What a new agent still lacks before anyone can give it work, and where to change that. */
function NoPlace(p: { page: AgentPage; d: AgentDefinition }) {
  if (placesOf(p.d).length > 0) return null;
  return (
    <Notice title={t("It has access to no place yet, so nobody can give it work")}>
      <p>{t("Once it can write in a team, you can assign it that team's tickets, or give it a task here.")}</p>
      {p.page.can_change && (
        <Link className="button" to={`/agents/a/${p.page.member.id}/edit#where`}>
          {t("Choose where it works")}
        </Link>
      )}
    </Notice>
  );
}

/** Whoever gives it work would otherwise learn this from a run that failed. */
function NoModel(p: { why: string }) {
  return (
    <Notice title={t("It cannot work now")}>
      <p>{fromServer(p.why)}</p>
      <Link className="button" to="/agents/models">
        {t("Look at the connected models")}
      </Link>
    </Notice>
  );
}

const atMost = (n: number) => plural(n, { one: "at most {n} dollar", other: "at most {n} dollars" });

/** Who added it or changed what it is, what follows from that, and how a person ends it (CODE-18). */
function AddedBy(p: { page: AgentPage }) {
  const { member, agent, tree } = p.page;
  const places = usePlaces();
  if (tree.by.length === 0) return null;
  return (
    <div className="notice boxed" role="status">
      <strong>{t("Added or changed by an agent, and no person has taken it over since")}</strong>
      <p className="who-list">
        {tree.by.map((id) => (
          <Who key={id} id={id} />
        ))}
      </p>
      <p>
        {tree.held_by ? (
          <>
            {t("It is paused, because this agent is paused or gone:")} <Who id={tree.held_by} />
          </>
        ) : (
          t("It can do no more than each of them may, spends from their budgets too, and pauses when one of them does.")
        )}
      </p>
      {tree.can_take_over && (
        <div className="actions">
          <FormButton op="agents.take_over" editing={`agent:${member.id}`} input={() => ({ agent: member.id, ...(agent ? { version: agent.version } : {}) })}>
            <p>{t("You agree with all of it as it is now. It no longer depends on those agents, and can do at most what you can do at this moment.")}</p>
            {tree.beyond_you.length > 0 && <p>{t("It could do less here than now, because you may not do as much: {places}.", { places: tree.beyond_you.map((b) => places.find((x) => x.value === b)?.name ?? b).join(", ") })}</p>}
          </FormButton>
        </div>
      )}
    </div>
  );
}

/** `because` is what the reason begins with, for someone who comes from what went wrong. */
export function PauseAgent(p: { agent: string; elsewhere?: boolean; name?: string; because?: string }) {
  return (
    <FormButton op="agents.pause" icon={<Pause aria-hidden="true" />} label={p.name ? t("Pause {name}", { name: p.name }) : t("Pause")} submit={t("Pause")} input={(form) => ({ agent: p.agent, why: String(form.get("why")) })}>
      <p>{p.elsewhere ? t("It can do nothing here until you let it go on. Its own program does not stop.") : t("It starts nothing new, and its runs wait. So does all that it added.")}</p>
      <TextField name="why" label={t("Why")} hint={t("Whoever wonders why it does nothing reads it.")} rows={2} required autoFocus {...(p.because !== undefined && { defaultValue: p.because })} />
    </FormButton>
  );
}

/** Everything that holds it. It goes on when all of it is over. */
function Holds(p: { page: AgentPage }) {
  const { member, can_pause } = p.page;
  // What was steered is shown with what else that covers.
  const holds = p.page.holds.filter((h) => !h.cause.startsWith("steering:"));
  if (holds.length === 0) return null;
  return (
    <Notice title={t("Paused")}>
      <ul className="plain">
        {holds.map((h) => (
          <li key={h.cause}>
            <bdi>{h.why}</bdi>{" "}
            <span className="small muted">
              <By of={h.by} /> <Time at={h.at} />
            </span>
          </li>
        ))}
      </ul>
      {can_pause && holds.some((h) => h.cause.startsWith("hand:")) && <Act op="agents.resume" input={{ agent: member.id }} />}
    </Notice>
  );
}

/** Its work waits because it may cost no more for now. */
function UsedUp(p: { page: AgentPage }) {
  const { used_up: up, can_change, member } = p.page;
  if (!up) return null;
  return (
    <Notice title={t("Its budget is used up")}>
      <p>
        {up.until == null ? (
          t("Its work waits until someone raises what it may cost.")
        ) : (
          <>
            {t("Its work waits, and goes on when the budget starts again:")} <Time at={up.until} />
          </>
        )}
      </p>
      {can_change && <Link to={`/agents/a/${member.id}/edit`}>{t("Raise what it may cost")}</Link>}
    </Notice>
  );
}

/** What it added or changed itself, which pauses with it. */
function Added(p: { page: AgentPage }) {
  const { agents, workflows } = p.page.tree;
  const name = useNames();
  if (agents.length + workflows.length === 0) return null;
  return (
    <Section title={t("What it added")} folded>
      <p className="muted">{t("This pauses when the agent does, and spends from its budget too.")}</p>
      <Rows label={t("What it added")}>
        {agents.map((id) => (
          <Row key={id} to={`/agents/a/${id}`} title={name(id)} />
        ))}
        {workflows.map((w) => (
          <Row key={w.id} to={`/workflows/w/${w.id}`} title={w.name} />
        ))}
      </Rows>
    </Section>
  );
}

export function OneAgent() {
  const { id = "" } = useParams();
  const go = useNavigate();
  const [version, setVersion] = useState<number>();
  const read = useRead("agents.get", { agent: id, ...(version ? { version } : {}) });
  const working = useRead("home.agents", { agent: id }).data?.agents[0]?.work;
  const who = useRead("access.member", { member: id }).data;
  const known = useRead("fleet.roster", { agent: id }).data?.agents[0];
  const versions = useRead("agents.versions", { agent: id }).data?.items ?? [];
  return (
    <Loaded read={read}>
      {(x) => {
        const d = x.agent?.definition;
        const about = d?.about || who?.about;
        return (
          <ObjectPage
            subject={`agent:${id}`}
            title={x.member.name}
            crumbs={[{ name: t("Agents"), to: "/agents/all" }]}
            status={!x.member.active ? <StatusMark mark="failed">{t("Retired")}</StatusMark> : x.paused ? <StatusMark mark="paused" tone="wait">{x.tree.held_by || x.holds.length > 0 ? t("Paused") : t("Paused, nobody answers for it")}</StatusMark> : x.used_up ? <StatusMark mark="paused" tone="wait">{t("Paused, its budget is used up")}</StatusMark> : <DoingNow work={working} outside={!d} />}
            facts={<For member={x.member} />}
            actions={
              x.member.active && (
                <>
                  {d && !x.paused && <Assign agent={id} d={d} />}
                  <MessageButton to={id} name={x.member.name} />
                  {/* Whoever sees it go wrong stops it at once. */}
                  {x.can_pause && !x.holds.some((h) => h.cause.startsWith("hand:")) && <PauseAgent agent={id} elsewhere={!d} />}
                </>
              )
            }
            more={
              x.member.active && (
                <>
                  <Retire agent={x.member} />
                  {d && x.can_change && (
                    <button type="button" className="button" onClick={() => void go(`/agents/a/${id}/edit`)}>
                      <Pencil aria-hidden="true" />
                      {t("Edit agent")}
                    </button>
                  )}
                  <SteerButton of={`agent:${id}`} />
                  {who?.can.edit && <EditProfile member={who.member} about={who.about} pictureOnly={d !== undefined} />}
                  {who?.can.sponsor && !who.paused && <ChangeSponsor agent={id} />}
                </>
              )
            }
            side={
              <>
                <Side title={t("Details")}>
                  <Facts
                    facts={[
                      [t("Runs"), d ? t("In Plumbline") : t("In a program of its own")],
                      ...(d
                        ? ([
                            [t("Model"), d.model ? <span key="model" className="mono">{d.model}</span> : t("The first one connected")],
                            [t("If that does not answer"), d.fallback ? <span key="fallback" className="mono">{d.fallback}</span> : t("It stops")],
                            [t("Thinks"), effortNames[d.effort ?? "medium"]],
                            ...(d.helpers?.length ? [[t("Can ask"), <bdi key="helpers">{d.helpers.join(", ")}</bdi>]] : []),
                            [t("One task"), d.limits?.dollars != null ? atMost(d.limits.dollars) : t("as the workflow allows")],
                            [t("30 days"), d.limits?.dollars_a_month != null ? atMost(d.limits.dollars_a_month) : t("no limit of its own")],
                          ] as [string, React.ReactNode][])
                        : []),
                    ]}
                  />
                </Side>
                <Questions by={`member:${id}`} />
                {versions.length > 0 && (
                  <Side title={t("Versions")}>
                    <ul className="plain">
                      {versions.map((v, i) => (
                        <li key={v.number}>
                          <button type="button" className="inline-choice" aria-pressed={(version ?? versions[0]?.number) === v.number} onClick={() => setVersion(i === 0 ? undefined : v.number)}>
                            {t("Version {n}", { n: v.number })}
                          </button>{" "}
                          <span className="small muted">
                            <By of={v.by} /> <Time at={v.at} />
                          </span>
                        </li>
                      ))}
                    </ul>
                  </Side>
                )}
              </>
            }
          >
            {!x.member.active && <WhyRetired agent={id} />}
            {version !== undefined && <Notice title={t("This is an earlier version")}>{t("The agent works by the latest one. To go back to this one, edit the agent and save this text again.")}</Notice>}
            {version === undefined && <Holds page={x} />}
            {version === undefined && <UsedUp page={x} />}
            {version === undefined && x.member.active && x.no_model && <NoModel why={x.no_model} />}
            {version === undefined && x.member.active && d && <NoPlace page={x} d={d} />}
            {x.member.active && <Steered of={`agent:${id}`} />}
            {who?.taken && <TakenAway taken={who.taken} />}
            {version === undefined && x.member.active && who?.paused && (
              <Notice title={t("This agent is paused")}>
                <p>{t("Nobody answers for it, because that person left or there never was one. It can do nothing until someone does.")}</p>
                {who.can.sponsor && <Act op="access.set_sponsor" input={{ agent: id }} primary done={t("You now answer for {name}", { name: x.member.name })} />}
              </Notice>
            )}
            <div>
              {about ? <Said text={about} /> : <p className="muted">{t("Nobody has said what it is for.")}</p>}
              {known && <Tally of={known} />}
            </div>
            {version === undefined && <FlagsOf agent={id} />}
            {version === undefined && x.member.active && <WorkOf agent={id} />}
            {version === undefined && x.member.active && !x.paused && <WhyWithout agent={id} />}
            {version === undefined && known && (
              <Section title={t("What came of its work")} actions={<AllOfIt agent={id} />}>
                <Lately of={known} />
                {d && <Quality agent={id} inside />}
              </Section>
            )}
            {version === undefined && <AddedBy page={x} />}
            {d && (
              <Section title={t("Instructions")} folded actions={x.can_change && !x.paused && <Improve agent={id} />}>
                <Said text={d.instructions ?? ""} />
                {x.text && (
                  <details>
                    <summary>{t("As text")}</summary>
                    <pre dir="ltr" className="source">{x.text}</pre>
                  </details>
                )}
              </Section>
            )}
            <May d={d} who={who} agent={id} />
            <CorrectionsOf agent={id} active={x.member.active} />
            {d && <Memory agent={id} name={x.member.name} on={d.memory ?? false} />}
            {d && <Comparisons agent={id} versions={versions.map((v) => v.number)} />}
            <Added page={x} />
            {x.member.active && !d && <Tokens member={id} folded />}
          </ObjectPage>
        );
      }}
    </Loaded>
  );
}
