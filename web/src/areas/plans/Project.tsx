// The page of one project: how far it has come by what can be shown, when it is likely to be done,
// and what is most likely to delay it (PLAN-6, PLAN-8, PLAN-9).
import { Megaphone, Pencil, Scissors } from "lucide-react";
import type { ReactNode } from "react";
import { Link, useParams } from "react-router";
import { useAct, useAll, useRead } from "../../api/client";
import type { Category, DelayCause, Forecast, Health, Ops, ProjectState } from "../../api/ops.gen";
import { list, number, plural, rich, t } from "../../text";
import { Act, By, Day, Facts, FormButton, Loaded, Menu, ObjectPage, Reference, RefusalText, Row, Rows, Said, Section, SelectField, Share, Side, StatusMark, SteerButton, Steered, TextField, Time, usePrefs, Who } from "../../ui";
import { TicketRows, dayName, isClosed } from "../tickets/state";
import { NewTicket } from "../tickets/NewTicket";
import { AskForTickets } from "../tickets/Proposals";
import { ProposalMark, titleOfGoal } from "../tickets/state";
import { DocumentRows, NewDocument } from "../documents/Documents";
import { WantedBy } from "./Customers";
import { GiveOutOfGoal } from "../agents/Free";
import { dollars } from "../agents/parts";
import { ChangeDirection, EarlierGoals, OpenDirections } from "./Direction";
import { GoesFirstNow, PutFirst } from "./First";
import { LateSteps } from "./LateSteps";
import { ProjectFields, cleared, fieldsOf, useTeams } from "./fields";
import { Reached } from "./Reached";
import { Reasons } from "./Slip";
import { Doubted, HowItStands, Late, Standing, healths, howLate, isOver, likely, states } from "./state";

type Detail = Ops["projects.get"]["output"];

/** How far it has come. What the number is made of is one press away, and what it leaves out stands beside it. */
function Progress(p: { detail: Detail }) {
  const { progress: x } = p.detail;
  const { full } = usePrefs();
  const onWord = x.on_word ?? [];
  const doubtful = onWord.filter((b) => b.word !== "shaken");
  const left = doubtful.filter((b) => b.word === "left").length;
  const shaken = onWord.filter((b) => b.word === "shaken");
  if (x.tickets === 0)
    return (
      <p className="muted">
        {t("No ticket belongs to it that you can see.")} {x.hidden > 0 && plural(x.hidden, { one: "1 ticket is somewhere you cannot see.", other: "{n} tickets are somewhere you cannot see." })}
      </p>
    );
  return (
    <div className="stacked">
      <details className="made-of" open={full}>
        <summary>
          <Share percent={x.percent} label={t("{n}% done", { n: x.percent })} />
        </summary>
        <ul className="figures">
          <li>{t("{done} of {n} tickets done", { done: x.done, n: x.tickets })}</li>
          {x.criteria > 0 && <li>{t("{done} of {n} criteria supported by evidence", { done: x.supported, n: x.criteria })}</li>}
          {x.changes > 0 && <li>{t("{done} of {n} pull requests merged", { done: x.merged, n: x.changes })}</li>}
          {x.hidden > 0 && <li>{plural(x.hidden, { one: "1 ticket is somewhere you cannot see, and not counted", other: "{n} tickets are somewhere you cannot see, and not counted" })}</li>}
        </ul>
      </details>
      {x.done_without_support.length > 0 && (
        <Section title={t("Marked done without the evidence")} folded note={number(x.done_without_support.length)}>
          <p>{t("These are done by their status, but not all of their acceptance criteria are supported. They count only for the part that is.")}</p>
          <TicketRows label={t("Done without evidence")} tickets={x.done_without_support} />
        </Section>
      )}
      {shaken.length > 0 && (
        <Section title={t("Built on something that was opened again")} folded note={number(shaken.length)}>
          <TicketRows label={t("Built on something that was opened again")} tickets={shaken} />
        </Section>
      )}
      {doubtful.length > 0 && (
        <Section title={t("Done on an agent's word")} folded note={left > 0 ? t("{left} of {n} with something left", { n: doubtful.length, left }) : number(doubtful.length)}>
          <TicketRows label={t("Done on an agent's word")} tickets={doubtful} plain />
        </Section>
      )}
    </div>
  );
}

function because(f: Forecast): string {
  const pace = f.of_teams
    ? plural(f.weeks, { one: "This is at the pace of the past week of its teams, which may be busy with other work too.", other: "This is at the pace of the past {n} weeks of its teams, which may be busy with other work too." })
    : plural(f.weeks, { one: "This is at the pace of the past week of this project.", other: "This is at the pace of the past {n} weeks of this project." });
  return `${t("The work that is left adds up to {n}.", { n: f.left })} ${pace} ${f.once ? t("It begins once {project} is done.", { project: f.once }) : ""}${f.more_hands ? ` ${t("{now} work on it now, and at most {before} did in one of those weeks. The early date counts on them to stay.", { now: f.more_hands.now, before: f.more_hands.before })}` : ""}${f.not_before ? ` ${t("Some of it was put off until {day}.", { day: dayName(f.not_before) })}` : ""}`;
}
const stands: Partial<Record<Category, string>> = {
  in_review: t("It is in review."),
  in_progress: t("It is being worked on."),
  backlog: t("It is still in the backlog."),
};
function why(cause: DelayCause): string {
  if ("chain" in cause) return `${stands[cause.chain.category] ?? t("Nobody has taken it.")} ${plural(cause.chain.behind, { one: "1 more waits on it.", other: "{n} more in a row wait on it." })}`;
  if ("elsewhere" in cause) return plural(cause.elsewhere, { one: "It waits on 1 unfinished ticket outside this project.", other: "It waits on {n} unfinished tickets outside this project." });
  const { early, late } = cause.project;
  return early && late ? t("It has to be done first, likely between {early} and {late}.", { early: dayName(early), late: dayName(late) }) : t("It has to be done first, and nothing says when that will be.");
}

/** Goals that go before it. Where it waits for something else, those change nothing for now. */
const turnsAfter = (d: Detail): string[] => (d.goes_after ?? []).filter((s) => !d.now.comes_later || (d.now.behind ?? []).includes(s));

/** Even if the coming weeks go well. Then why is what its page is for. */
const cannotBeInTime = (d: Detail): boolean => (d.slip?.late?.at_least ?? 0) > 0;

/** What was taken out of it, to see that it was, and to take it back. */
function LeftOut(p: { detail: Detail }) {
  const { left_out: all = [], project } = p.detail;
  if (all.length === 0) return null;
  return (
    <Section title={t("Left out")} folded note={number(all.length)}>
      <Rows label={t("Left out")}>
        {all.map((x) => (
          <Row
            key={x.ticket.id}
            title={x.ticket.title}
            to={`/tickets/t/${x.ticket.id}`}
            meta={
              <>
                <Who id={x.member} /> <Time at={x.at} />
              </>
            }
            actions={!isOver(project) && <Act op="projects.take_back" of={x.ticket.title} label={t("Take back")} input={{ project: project.id, tickets: [x.ticket.id] }} />}
          />
        ))}
      </Rows>
    </Section>
  );
}

function Outlook(p: { detail: Detail }) {
  const { forecast, delays, slip, project, progress } = p.detail;
  const isLate = cannotBeInTime(p.detail);
  const me = useRead("access.me", {}).data?.id;
  // With nothing to do, any day would be a guess.
  if (progress.tickets === 0 && delays.length === 0) return null;
  return (
    <Section title={isLate ? t("Why it is late") : t("When it is likely to be done")} folded={!isLate} {...(forecast && !isLate ? { note: likely(forecast) } : {})}>
      {forecast ? (
        <div className="stacked">
          <p className="forecast">
            <strong>{isLate && slip?.late ? howLate(slip.late) : likely(forecast)}</strong>
          </p>
          <p className="muted">
            {isLate && `${likely(forecast)}. `}
            {project.target && `${t("The target is {day}.", { day: dayName(project.target) })} `}
            {because(forecast)}
          </p>
        </div>
      ) : (
        <div className="stacked">
          {isLate && slip?.late && (
            <p className="forecast">
              <strong>{howLate(slip.late)}</strong>
            </p>
          )}
          <p className="muted">
            {isLate && project.target && `${t("The target is {day}.", { day: dayName(project.target) })} `}
            {t("Too little has been finished to say when it will be done. A forecast needs three weeks of finished work, in this project or by its teams.")}
          </p>
        </div>
      )}
      <Reasons slip={slip} />
      {delays.length > 0 && (
        <>
          <h3>{t("Most likely to delay it")}</h3>
          <ol className="delays">
            {delays.map((d) => (
              <li key={`${d.subject} ${d.why}`}>
                <Reference subject={d.subject} plain /> <span className="muted">{why(d.cause)}</span>
              </li>
            ))}
          </ol>
        </>
      )}
      {p.detail.kept && isLate && <p className="muted">{rich("{who} said {time} that the target stays.", { who: <By key="who" of={p.detail.kept.by} />, time: <Time key="time" at={p.detail.kept.at} /> })}</p>}
      {isLate && <LateSteps detail={p.detail} keeps={!p.detail.kept && project.lead === me} />}
      {!isLate && !isOver(project) && progress.tickets > progress.done && (
        <p>
          <Link className="button" to={`/plans/p/${project.id}/less`}>
            <Scissors aria-hidden="true" />
            {t("Choose what to leave out")}
          </Link>
        </p>
      )}
    </Section>
  );
}

function Milestones(p: { detail: Detail }) {
  if (p.detail.milestones.length === 0) return null;
  return (
    <Section title={t("Milestones")} folded note={number(p.detail.milestones.length)}>
      <ul className="milestones">
        {p.detail.milestones.map((m) => (
          <li key={m.id}>
            <bdi>{m.name}</bdi>
            <span className="muted small">{m.date ? <Day day={m.date} /> : t("No date")}</span>
            <Share percent={m.progress.percent} label={m.progress.tickets ? t("{n} percent of {tickets}", { n: m.progress.percent, tickets: plural(m.progress.tickets, { one: "1 ticket", other: "{n} tickets" }) }) : t("No tickets")} />
          </li>
        ))}
      </ul>
    </Section>
  );
}

function PostUpdate(p: { project: Detail["project"] }) {
  const { project } = p;
  return (
    <FormButton op="projects.post_update" icon={<Megaphone aria-hidden="true" />} submit={t("Post")} input={(form) => ({ project: project.id, health: form.get("health") as Health, text: String(form.get("text")) })}>
      <SelectField name="health" label={t("How is it going")} defaultValue={project.health ?? "on_track"} options={Object.entries(healths).map(([value, h]) => ({ value, name: h.name }))} />
      <TextField name="text" label={t("What to know")} rows={5} required autoFocus />
    </FormButton>
  );
}
/** Where nobody has said anything yet, the way to do so is behind "More", and a part that says so takes no room. */
function Updates(p: { detail: Detail }) {
  const { updates, project } = p.detail;
  const { full } = usePrefs();
  if (updates.length === 0 && !full) return null;
  return (
    <Section
      title={t("Updates")}
      folded
      note={number(updates.length)}
      actions={
        <PostUpdate project={project} />
      }
    >
      {updates.length === 0 && <p className="muted">{t("Nobody has said how it is going. The numbers above come by themselves, and an update says what they do not.")}</p>}
      <ul className="updates">
        {updates.map((u) => {
          const h = healths[u.health];
          return (
            <li key={u.seq}>
              <header>
                <StatusMark mark={h.mark} tone={h.tone}>
                  {h.name}
                </StatusMark>
                <By of={u.by} />
                <Time at={u.at} />
              </header>
              <Said text={u.text} />
            </li>
          );
        })}
      </ul>
    </Section>
  );
}

const usePapers = (project: string) => useAll("documents.list", { project }).data?.items ?? [];
function Papers(p: { project: string }) {
  const all = usePapers(p.project);
  const { full } = usePrefs();
  if (all.length === 0 && !full) return null;
  return (
    <Section title={t("Documents")} folded note={number(all.length)} actions={<NewDocument at={`project:${p.project}`} />}>
      {all.length > 0 ? <DocumentRows label={t("Documents")} documents={all} /> : <p className="muted">{t("Nothing is written down yet. A specification says what the tickets together should achieve.")}</p>}
    </Section>
  );
}

/** How a goal gets its tickets: someone adds one, or an agent proposes them all. */
function Add(p: { project: Detail["project"]; first: boolean }) {
  const { project: x } = p;
  const teams = useTeams().filter((o) => x.teams.includes(o.value));
  const [team] = teams;
  if (!team || isOver(x)) return null;
  return (
    <div className="actions">
      <NewTicket team={team.value} teams={teams} project={x.id} />
      <AskForTickets team={team.value} teams={teams} project={{ id: x.id, goal: x.goal || x.name }} primary={p.first} />
    </div>
  );
}
/** What was asked for and is not decided. */
function Proposed(p: { all: Detail["proposals"] }) {
  const { all } = p;
  if (all.length === 0) return null;
  return (
    <Section title={t("Proposed tickets")}>
      <Rows label={t("Proposed tickets")}>
        {all.map((x) => (
          <Row key={x.id} title={titleOfGoal(x.goal)} to={`/tickets/proposal/${x.id}`} meta={x.writer && <Who id={x.writer} />} status={<ProposalMark state={x.state} />} />
        ))}
      </Rows>
    </Section>
  );
}

/** So many tickets are read at a glance. Of more, how they stand is said first, and each is one press away. */
const FEW = 6;
const byState = (all: { category: Category }[]): string => {
  const n = (c: Category) => all.filter((x) => x.category === c).length;
  const parts = [
    n("in_review") > 0 && t("{n} in review", { n: n("in_review") }),
    n("in_progress") > 0 && t("{n} in progress", { n: n("in_progress") }),
    n("not_started") > 0 && t("{n} not started", { n: n("not_started") }),
    n("backlog") + n("triage") > 0 && t("{n} not planned", { n: n("backlog") + n("triage") }),
  ];
  return list(parts.filter((x) => x !== false));
};

export function OneProject() {
  const { id = "" } = useParams();
  const change = useAct("projects.edit");
  const read = useRead("projects.get", { project: id });
  const known = useRead("projects.tickets", { project: id }).data;
  const tickets = known ?? [];
  const papers = usePapers(id);
  const { full } = usePrefs();
  const roadmap = useRead("initiatives.roadmap", {}).data ?? [];
  const spent = useRead("usage.costs", { goal: `project:${id}`, days: 1 }).data?.goals?.[0]?.cost;
  const cost = spent && spent.models + spent.machines;
  return (
    <Loaded read={read}>
      {(d) => {
        const x = d.project;
        const open = tickets.filter((k) => !isClosed(k.category));
        const closed = tickets.filter((k) => isClosed(k.category));
        const begun = d.progress.tickets + d.progress.hidden > 0;
        const before = roadmap.flatMap((l) => l.projects).filter((s) => s.project.after.includes(id));
        const facts: [string, ReactNode][] = [
          [
            t("State"),
            <Menu
              key="state"
              label={t("Change state")}
              keys="s"
              className="inline-choice"
              button={states[x.state].name}
              choices={(Object.keys(states) as ProjectState[]).map((s) => ({ name: states[s].name, chosen: s === x.state, run: () => change.mutate({ project: id, state: s }) }))}
            />,
          ],
          ...(x.state_by ? [[t("Set by"), <By key="by" of={x.state_by} />] as [string, ReactNode]] : []),
          ...(d.updates[0] ? [[t("Last said"), <span key="said" className="stacked"><span>{healths[d.updates[0].health].name}</span><By of={d.updates[0].by} /></span>] as [string, ReactNode]] : []),
          [t("Lead"), x.lead ? <Who key="lead" id={x.lead} /> : t("Nobody")],
          [t("Teams"), <span key="teams" className="stacked">{x.teams.map((team) => <Link key={team} to={`/tickets/${team}/views?project=${id}`}><bdi>{team}</bdi></Link>)}</span>],
          ...(x.start ? [[t("Start"), <Day key="start" day={x.start} />] as [string, ReactNode]] : []),
          ...(x.target ? [[t("Target date"), <Day key="target" day={x.target} />] as [string, ReactNode]] : []),
          ...(x.initiative ? [[t("Part of"), <Reference key="goal" subject={`initiative:${x.initiative}`} plain />] as [string, ReactNode]] : []),
          ...(x.after.length ? [[t("After"), <span key="after" className="stacked">{x.after.map((a) => <Reference key={a} subject={`project:${a}`} plain />)}</span>] as [string, ReactNode]] : []),
          ...(cost ? [[t("Agents and machines"), <span key="cost">{t("{amount} spent", { amount: dollars(cost) })}</span>] as [string, ReactNode]] : []),
          ...(before.length ? [[t("Before"), <span key="before" className="stacked">{before.map((s) => <Reference key={s.project.id} subject={`project:${s.project.id}`} plain />)}</span>] as [string, ReactNode]] : []),
        ];
        return (
          <ObjectPage
            subject={`project:${id}`}
            title={x.name}
            crumbs={[
              { name: t("Goals"), to: "/plans" },
              { name: t("Projects"), to: "/plans/projects" },
            ]}
            status={<Standing now={d.now} over={isOver(x)} />}
            facts={
              <>
                <Doubted now={d.now} />
                <Late late={d.slip?.late} />
              </>
            }
            actions={
              <>
                {!d.first && !isOver(x) && x.state !== "paused" && <PutFirst project={x} />}
                <ChangeDirection key={x.state} project={x} />
              </>
            }
            more={
              <>
                <SteerButton of={`project:${id}`} />
                {d.updates.length === 0 && !full && <PostUpdate project={x} />}
                {papers.length === 0 && !full && <NewDocument at={`project:${id}`} />}
                <FormButton op="projects.edit" icon={<Pencil aria-hidden="true" />} editing={`project:${id}`} submit={t("Save")} input={(form) => ({ project: id, clear: cleared(form), ...fieldsOf(form) })}>
                  <ProjectFields project={x} />
                </FormButton>
              </>
            }
            side={
              <Side title={t("Details")}>
                <Facts facts={facts} />
                <RefusalText error={change.error} />
              </Side>
            }
          >
            <Steered of={`project:${id}`} />
            <GoesFirstNow first={d.first} after={turnsAfter(d)} />
            <OpenDirections project={x} />
            {x.goal && <Said text={x.goal} />}
            <Proposed all={d.proposals} />
            <Reached detail={d} add={<Add project={x} first={false} />} />
            {begun && (!d.outcome || d.now.doubt || open.length > 0) && (
              <>
                <Section title={t("Where it stands")} actions={d.now.ready > 0 && !isOver(x) && x.state !== "paused" && !d.now.comes_later && <GiveOutOfGoal project={id} />}>
                  <HowItStands now={d.now} over={isOver(x)} />
                  <Progress detail={d} />
                </Section>
                {!isOver(x) && cannotBeInTime(d) && <Outlook detail={d} />}
              </>
            )}
            {known && !begun && (
              <Section title={t("Tickets")} actions={<Add project={x} first />}>
                <p className="muted">{isOver(x) ? t("No ticket belonged to it.") : t("There are none yet. An agent can propose them from the goal, and you decide which are created.")}</p>
              </Section>
            )}
            {(open.length > 0 || (begun && !isOver(x) && !d.outcome)) && (
              <Section title={t("Open tickets")} {...(open.length > FEW ? { folded: true, note: byState(open) } : {})} actions={<Add project={x} first={false} />}>
                {open.length > 0 ? <TicketRows label={t("Open tickets")} tickets={open} /> : <p className="muted">{t("None that you can see.")}</p>}
              </Section>
            )}
            {begun && !isOver(x) && !d.outcome && !cannotBeInTime(d) && <Outlook detail={d} />}
            <LeftOut detail={d} />
            <Milestones detail={d} />
            <WantedBy about={`project:${id}`} />
            <Updates detail={d} />
            <EarlierGoals project={id} />
            <Papers project={id} />
            {closed.length > (d.outcome ? d.outcome.cancelled.length + d.outcome.finished.length : 0) && (
              <Section title={t("Closed tickets")} folded note={number(closed.length)}>
                <TicketRows label={t("Closed tickets")} tickets={closed} />
              </Section>
            )}
          </ObjectPage>
        );
      }}
    </Loaded>
  );
}
