// Changing what a goal is, stopping work on it, or taking it up again, in one place (PLAN-16): what
// it means for each ticket, and the button that makes it happen.
import { Bot, ChevronDown, GitPullRequest, Pencil, Plus, Signpost } from "lucide-react";
import { type ReactNode, useState } from "react";
import { Link, useNavigate, useParams } from "react-router";
import { type Refused, plainly, useAct, useRead } from "../../api/client";
import type { TicketAffected as Affected, DirectionKind, DirectionOut, DirectionSeen, DirectionState, TicketFate as Fate, NewTicket, Project, WorkOn } from "../../api/ops.gen";
import { number, plural, t } from "../../text";
import { By, Dialog, Facts, Form, FormButton, Loaded, type Mark, Menu, Notice, ObjectPage, Reference, RefusalText, Said, Section, SelectField, Side, StatusMark, Tag, TextField, Time, type Tone, Who } from "../../ui";
import { State } from "../tickets/state";
import { dollars } from "../workflows/common";

const kinds: Record<DirectionKind, { name: string; title: (project: string) => string; mark: string }> = {
  new_goal: { name: t("It has another goal"), title: (project) => t("Change the goal of {project}", { project }), mark: t("Another goal") },
  stop: { name: t("Stop work on it for now"), title: (project) => t("Stop work on {project}", { project }), mark: t("Stop") },
  go_on: { name: t("Take it up again"), title: (project) => t("Take up {project} again", { project }), mark: t("Take up again") },
};
export const directionTitle = (kind: DirectionKind, project: string): string => kinds[kind].title(project);
const stateMarks: Record<DirectionState, { name: string; mark: Mark; tone?: Tone }> = {
  open: { name: t("Nothing has changed yet"), mark: "empty", tone: "wait" },
  partly: { name: t("Partly done"), mark: "half", tone: "wait" },
  agreed: { name: t("Done"), mark: "done", tone: "good" },
  dropped: { name: t("Dropped"), mark: "crossed" },
};
export function DirectionMark(p: { state: DirectionState }) {
  const s = stateMarks[p.state];
  return (
    <StatusMark mark={s.mark} {...(s.tone ? { tone: s.tone } : {})}>
      {s.name}
    </StatusMark>
  );
}

/** What happens to a ticket and to the work on it, as one choice. */
type Choice = { fate: Fate; work: WorkOn };
const choices: { is: Choice; name: string; done: string; note: string }[] = [
  { is: { fate: "keep", work: "go_on" }, name: t("Goes on"), done: t("Went on"), note: t("Whoever works on it is told what changed") },
  { is: { fate: "keep", work: "start_over" }, name: t("Starts over"), done: t("Started over"), note: t("Agents begin again, knowing what changed") },
  { is: { fate: "keep", work: "stop" }, name: t("Stops for now"), done: t("Stopped"), note: t("What was made is kept, and it can be taken up again") },
  { is: { fate: "aside", work: "stop" }, name: t("Set aside"), done: t("Was set aside"), note: t("Work on it stops, and it goes to the backlog") },
  { is: { fate: "cancel", work: "stop" }, name: t("Cancelled"), done: t("Was cancelled"), note: t("Work on it stops, and the reason is on the ticket") },
];
const back = { is: { fate: "back", work: "go_on" } as Choice, name: t("Taken up again"), done: t("Was taken up again"), note: t("Runs that were stopped go on") };
const rewritten: Record<WorkOn, { name: string; done: string }> = {
  go_on: { name: t("Changes, and goes on"), done: t("Changed, and went on") },
  start_over: { name: t("Changes, and starts over"), done: t("Changed, and started over") },
  stop: { name: t("Changes, and stops"), done: t("Changed, and stopped") },
};
/** Nobody has begun, so there is nothing that could go on. */
const rests = (a: Affected): boolean => ["backlog", "not_started", "cancelled"].includes(a.ticket.category);
function sayFate(a: Affected): string {
  if (a.fate === "keep" && a.work === "go_on" && rests(a)) return t("No change");
  const found = a.fate === "rewrite" ? rewritten[a.work] : [...choices, back].find((c) => c.is.fate === a.fate && (c.is.work === a.work || a.fate !== "keep"));
  return (a.done ? found?.done : found?.name) ?? "";
}

/** It was to stop, and is worked on or finished all the same. */
const wentOn = (a: Affected): boolean => !!a.done && a.work === "stop" && ["in_progress", "in_review", "done"].includes(a.ticket.category);

/** Whether the agent that held a ticket was told, and what it does now. */
function Told(p: { of: Affected }) {
  const { done, now_on: now, ticket } = p.of;
  if (!done?.told) return null;
  return (
    <span className="effect-told small">
      <Who id={done.told} />
      {done.heard_at ? (
        <span className="muted">
          {t("told")} <Time at={done.heard_at} />
        </span>
      ) : (
        <StatusMark mark="empty" tone="wait">
          {t("Not told yet")}
        </StatusMark>
      )}
      {now && now.id !== ticket.id && (
        <span>
          {t("Now on")} <Reference subject={`ticket:${now.id}`} plain />
        </span>
      )}
    </span>
  );
}
/** How far it got around, said once for all. */
function Heard(p: { tickets: Affected[] }) {
  const told = p.tickets.filter((a) => a.done?.told);
  const all = new Set(told.map((a) => a.done?.told));
  const left = new Set(told.filter((a) => !a.done?.heard_at).map((a) => a.done?.told));
  if (all.size === 0) return null;
  if (left.size === 0) return <p>{plural(all.size, { one: "The agent that worked on it was told.", other: "All {n} agents that worked on it were told." })}</p>;
  return (
    <p>
      {t("{n} of {all} agents were told.", { n: all.size - left.size, all: all.size })} <span className="muted">{t("The others hear it with the next thing they do here.")}</span>
    </p>
  );
}

type Difference = "plan" | "goal" | "new" | "gone" | "words" | "status" | "holder" | "runs" | "pull_requests";
const differences: Record<Difference, string> = {
  plan: t("What is to happen was edited"),
  goal: t("The goal was changed"),
  new: t("It was added"),
  gone: t("It was finished, or left the project"),
  words: t("What it says changed"),
  status: t("Its status changed"),
  holder: t("Someone else works on it, or nobody does"),
  runs: t("Its runs changed"),
  pull_requests: t("Its pull requests changed"),
};
/** What is different, as the server says it when it refuses. */
function Different(p: { error: Refused | null }) {
  const changed = (p.error?.refusal.detail as { changed?: Record<string, Difference[]> } | undefined)?.changed;
  if (!changed) return <RefusalText error={p.error} />;
  return (
    <Notice title={t("Something changed since you were shown this")}>
      <p>{t("Nothing happened. This page shows how it is now. Look at what is different, and agree again.")}</p>
      <ul>
        {Object.entries(changed).map(([subject, what]) => (
          <li key={subject}>
            {!subject.startsWith("direction:") && (
              <>
                <Reference subject={subject} plain />:{" "}
              </>
            )}
            {what.map((w) => differences[w]).join(". ")}
          </li>
        ))}
      </ul>
    </Notice>
  );
}

function Rewrite(p: { of: Affected; direction: string; onClose: () => void }) {
  const { of: a } = p;
  const criteria = (a.new_criteria ?? a.criteria).join("\n");
  return (
    <Dialog open label={t("Change what the ticket asks for")} onClose={p.onClose}>
      <Form
        op="directions.alter"
        submit={t("Use this")}
        onCancel={p.onClose}
        onDone={p.onClose}
        input={(form) => ({
          direction: p.direction,
          tickets: [
            {
              ticket: a.ticket.id,
              fate: "rewrite" as Fate,
              work: form.get("work") as WorkOn,
              title: String(form.get("title")),
              description: String(form.get("description")),
              criteria: String(form.get("criteria"))
                .split("\n")
                .map((c) => c.trim())
                .filter(Boolean),
            },
          ],
        })}
      >
        <TextField name="title" label={t("Title")} defaultValue={a.new_title ?? a.ticket.title} required autoFocus />
        <TextField name="description" label={t("Description")} rows={6} defaultValue={a.new_description ?? a.description} />
        <TextField name="criteria" label={t("Acceptance criteria")} hint={t("One on each line.")} rows={4} defaultValue={criteria} />
        <SelectField
          name="work"
          label={t("Whoever works on it")}
          defaultValue={a.fate === "rewrite" ? a.work : "go_on"}
          options={[
            { value: "go_on", name: t("Goes on, and is told") },
            { value: "start_over", name: t("Starts over") },
            { value: "stop", name: t("Stops for now") },
          ]}
        />
      </Form>
    </Dialog>
  );
}

function Effect(p: { of: Affected; direction: DirectionOut; changed: boolean }) {
  const { of: a, direction: d } = p;
  const alter = useAct("directions.alter");
  const [writing, setWriting] = useState(false);
  const id = a.ticket.id;
  const set = (is: Choice) => alter.mutate({ direction: d.direction.id, tickets: [{ ticket: id, ...is }] });
  const offered = a.ticket.category === "cancelled" ? [back] : rests(a) && d.direction.kind === "go_on" ? [back, ...choices] : choices;
  const isAt = (c: Choice) => a.fate === c.fate && (a.work === c.work || c.fate !== "keep");
  const live = a.runs.filter((r) => !r.is_over);
  return (
    <li>
      <div className="effect-ticket">
        <Link to={`/tickets/t/${id}`}>
          <bdi>{a.ticket.title}</bdi>
        </Link>
        {a.new_title && a.new_title !== a.ticket.title && !a.done && <span className="small">{t("becomes “{title}”", { title: a.new_title })}</span>}
        <span className="effect-facts muted small">
          <State ticket={a.ticket} />
          {live.map((r) => (
            <Link key={r.id} to={`/workflows/r/${r.id}`}>
              <Bot aria-hidden="true" /> {r.is_paused ? t("Paused run") : t("Run at work")}
            </Link>
          ))}
          {a.pulls.map((x) => (
            <Link key={x.id} to={`/pulls/${x.id}`}>
              <GitPullRequest aria-hidden="true" /> <bdi>{x.title}</bdi>
            </Link>
          ))}
        </span>
        <Told of={a} />
      </div>
      <span className="effect-spent small">{a.spent > 0 ? t("{amount} spent", { amount: dollars(a.spent) }) : ""}</span>
      <div className="effect-choice">
        {a.done || !d.can_edit ? (
          <span>{sayFate(a)}</span>
        ) : (
          <Menu
            className="inline-choice"
            label={t("What happens to {ticket}", { ticket: a.ticket.title })}
            button={
              <>
                {sayFate(a)} <ChevronDown aria-hidden="true" />
              </>
            }
            choices={[
              ...offered.map((c) => ({ name: c === choices[0] && rests(a) ? t("No change") : c.name, note: c.note, chosen: isAt(c.is), run: () => set(c.is) })),
              ...(a.ticket.category === "cancelled" ? [] : [{ name: t("Asks for something else"), note: t("Change its title, description or criteria"), chosen: a.fate === "rewrite", run: () => setWriting(true) }]),
            ]}
          />
        )}
        {p.changed && !a.done && <Tag tone="wait">{t("Changed since you opened this")}</Tag>}
        {!a.done && d.direction.state !== "dropped" && !a.may_change && <span className="muted small">{t("Someone else has to agree")}</span>}
        {a.done?.problem && <span className="small">{plainly(a.done.problem)}</span>}
        <RefusalText error={alter.error} />
      </div>
      {writing && <Rewrite of={a} direction={d.direction.id} onClose={() => setWriting(false)} />}
    </li>
  );
}

function NewOnes(p: { of: DirectionOut }) {
  const { direction: x } = p.of;
  const alter = useAct("directions.alter");
  const canEdit = p.of.can_edit && !x.new_done;
  if (!canEdit && x.new.length === 0) return null;
  return (
    <Section
      title={t("New tickets")}
      actions={
        canEdit && (
          <FormButton
            op="directions.alter"
            label={t("Add a ticket")}
            icon={<Plus aria-hidden="true" />}
            submit={t("Add")}
            input={(form) => ({ direction: x.id, new: [...x.new, { title: String(form.get("title")), description: String(form.get("description")) } as NewTicket] })}
          >
            <TextField name="title" label={t("Title")} required autoFocus />
            <TextField name="description" label={t("Description")} rows={4} />
          </FormButton>
        )
      }
    >
      {x.new.length === 0 && <p className="muted">{t("None. Add what the project needs now and no ticket asks for.")}</p>}
      <ul className="ticket-fates">
        {x.new_done
          ? x.made.map((id) => (
              <li key={id}>
                <Reference subject={`ticket:${id}`} />
              </li>
            ))
          : x.new.map((n, i) => (
              <li key={`${i} ${n.title}`}>
                <bdi>{n.title}</bdi>
                <span />
                {canEdit && (
                  <button type="button" className="button" onClick={() => alter.mutate({ direction: x.id, new: x.new.filter((_, at) => at !== i) })}>
                    {t("Leave out")}
                  </button>
                )}
              </li>
            ))}
      </ul>
      {!x.new_done && x.new.length > 0 && !p.of.may_create && <p className="muted small">{t("Someone who can write to the team has to agree to these.")}</p>}
      <RefusalText error={alter.error} />
    </Section>
  );
}

function GoalChange(p: { of: DirectionOut }) {
  const { direction: x, goal_now: now } = p.of;
  if (x.kind !== "new_goal") return null;
  if (x.goal_done) return <Said text={x.goal} />;
  return (
    <div className="goal-change">
      <div>
        <h2>{t("The goal now")}</h2>
        {now ? <Said text={now} /> : <p className="muted">{t("Nobody has written one.")}</p>}
      </div>
      <div>
        <h2>{t("What it becomes")}</h2>
        <Said text={x.goal} />
      </div>
    </div>
  );
}

/** One choice for a whole group, because twenty tickets are twenty times the same press. */
function AllOfThem(p: { of: Affected[]; direction: DirectionOut }) {
  const { of: all, direction: d } = p;
  const alter = useAct("directions.alter");
  const open = all.filter((a) => !a.done && a.ticket.category !== "cancelled" && a.fate !== "rewrite");
  if (!d.can_edit || open.length < 2) return null;
  const set = (is: Choice) => alter.mutate({ direction: d.direction.id, tickets: open.map((a) => ({ ticket: a.ticket.id, ...is })) });
  const offered = d.direction.kind === "go_on" && open.every(rests) ? [back, ...choices] : choices;
  return (
    <>
      <Menu
        label={t("Change all of these")}
        button={
          <>
            {t("Change all of these")} <ChevronDown aria-hidden="true" />
          </>
        }
        choices={offered.map((c) => ({ name: c.name, note: c.note, run: () => set(c.is) }))}
      />
      <RefusalText error={alter.error} />
    </>
  );
}

const groups: { name: string; is: (a: Affected) => boolean }[] = [
  { name: t("Went on all the same"), is: wentOn },
  { name: t("No longer wanted"), is: (a) => a.fate === "aside" || a.fate === "cancel" },
  { name: t("Stops"), is: (a) => a.fate === "keep" && a.work === "stop" },
  { name: t("Changes"), is: (a) => a.fate === "rewrite" || a.work === "start_over" },
  { name: t("Taken up again"), is: (a) => a.fate === "back" },
  { name: t("Stays as it is"), is: (a) => a.fate === "keep" && a.work === "go_on" },
];

function Shown(p: { of: DirectionOut }) {
  const d = p.of;
  const x = d.direction;
  const agree = useAct("directions.agree");
  const drop = useAct("directions.drop");
  // What was there when they began to read, to mark what changed under their eyes.
  const [opened, setOpened] = useState<DirectionSeen>(d.seen);
  const isOpen = x.state === "open" || x.state === "partly";
  const changed = (id: string) => isOpen && JSON.stringify(opened.tickets[id]) !== JSON.stringify(d.seen.tickets[id]);
  const spent = d.tickets.reduce((sum, a) => sum + a.spent, 0);
  const live = d.tickets.flatMap((a) => a.runs).filter((r) => !r.is_over).length;
  const facts: [string, ReactNode][] = [
    [t("Project"), <Reference key="project" subject={`project:${x.project}`} plain />],
    [t("Wanted by"), <By key="by" of={x.by} />],
    [t("When"), <Time key="at" at={x.at} />],
    [t("Tickets"), d.tickets.length],
    [t("Pull requests"), new Set(d.tickets.flatMap((a) => a.pulls.map((y) => y.id))).size],
    [t("Runs at work"), live],
    [t("Spent so far"), dollars(spent)],
    ...(x.goal_done ? [[t("Agreed by"), <By key="done" of={x.goal_done.by} />] as [string, ReactNode]] : []),
  ];
  const press = () => agree.mutate({ direction: x.id, seen: d.seen }, { onSettled: () => setOpened(d.seen) });
  return (
    <ObjectPage
      subject={`direction:${x.id}`}
      title={directionTitle(x.kind, d.project)}
      crumbs={[
        { name: t("Goals"), to: "/plans" },
        { name: d.project, to: `/plans/p/${x.project}` },
      ]}
      status={<DirectionMark state={x.state} />}
      actions={
        isOpen && (
          <>
            {d.can_edit && (
              <FormButton
                op="directions.alter"
                label={x.kind === "new_goal" && !x.goal_done ? t("Edit goal and reason") : t("Edit reason")}
                icon={<Pencil aria-hidden="true" />}
                submit={t("Save")}
                editing={`direction:${x.id}`}
                input={(form) => ({ direction: x.id, why: String(form.get("why")), ...(form.has("goal") ? { goal: String(form.get("goal")) } : {}) })}
              >
                {x.kind === "new_goal" && !x.goal_done && <TextField name="goal" label={t("What the goal becomes")} rows={5} required defaultValue={x.goal} />}
                <TextField name="why" label={t("Why")} rows={3} required defaultValue={x.why} />
              </FormButton>
            )}
            {d.can_edit && (
              <button type="button" className="button" onClick={() => drop.mutate({ direction: x.id })}>
                {t("Drop")}
              </button>
            )}
            {d.yours > 0 && (
              <button type="button" className="button primary" aria-busy={agree.isPending} aria-disabled={agree.isPending} onClick={press}>
                {d.others > 0 ? t("Agree to your part") : t("Agree")}
              </button>
            )}
          </>
        )
      }
      side={
        <Side title={t("Details")}>
          <Facts facts={facts} />
        </Side>
      }
    >
      <Different error={agree.error} />
      <RefusalText error={drop.error} />
      {isOpen && d.others > 0 && (
        <Notice title={plural(d.others, { one: "1 part waits for someone else", other: "{n} parts wait for someone else" })}>
          <p>{t("You agree for what you may change yourself. The rest waits for someone who may change it. They see it under Now.")}</p>
        </Notice>
      )}
      <GoalChange of={d} />
      <Section title={t("Why")}>
        <Said text={x.why} />
      </Section>
      <Heard tickets={d.tickets} />
      {d.tickets.length === 0 && isOpen && <p className="muted">{t("No ticket of the project is affected.")}</p>}
      {groups.map((g) => {
        const its = d.tickets.filter((a) => groups.find((x) => x.is(a)) === g);
        return its.length === 0 ? null : (
          <Section key={g.name} title={g.name} note={number(its.length)} actions={<AllOfThem of={its} direction={d} />}>
            <ul className="ticket-fates">
              {its.map((a) => (
                <Effect key={a.ticket.id} of={a} direction={d} changed={changed(a.ticket.id)} />
              ))}
            </ul>
          </Section>
        );
      })}
      {d.hidden > 0 && <p className="muted">{plural(d.hidden, { one: "1 more ticket is somewhere you cannot see.", other: "{n} more tickets are somewhere you cannot see." })}</p>}
      <NewOnes of={d} />
    </ObjectPage>
  );
}
export function OneDirection() {
  const { id = "" } = useParams();
  const read = useRead("directions.get", { direction: id });
  return <Loaded read={read}>{(d) => <Shown key={id} of={d} />}</Loaded>;
}

/** On the page of a project: says what should become of it, and leads to what that means. */
export function ChangeDirection(p: { project: Project }) {
  const go = useNavigate();
  const over = p.project.state === "done" || p.project.state === "cancelled";
  const usual: DirectionKind = over || p.project.state === "paused" ? "go_on" : "new_goal";
  const [kind, setKind] = useState<DirectionKind>(usual);
  const offered = (Object.keys(kinds) as DirectionKind[]).filter((k) => !over || k === "go_on");
  return (
    <FormButton
      op="directions.propose"
      icon={<Signpost aria-hidden="true" />}
      submit={t("See what it means")}
      input={(form) => ({ project: p.project.id, kind, why: String(form.get("why")), ...(kind === "new_goal" ? { goal: String(form.get("goal")) } : {}) })}
      onDone={(made) => void go(`/plans/d/${made.direction.id}`)}
    >
      <p className="muted">{t("Nothing changes yet. You see first what it means for each ticket, run and pull request.")}</p>
      <SelectField name="kind" label={t("What should happen")} defaultValue={usual} options={offered.map((value) => ({ value, name: kinds[value].name }))} onChange={(k) => setKind(k as DirectionKind)} />
      {kind === "new_goal" && <TextField name="goal" label={t("What the goal becomes")} rows={5} required defaultValue={p.project.goal} />}
      <TextField name="why" label={t("Why")} tell={t("Everyone who works on it is told, agents too.")} rows={3} required />
    </FormButton>
  );
}

/** What waits for someone to agree, above everything else on a project's page. */
export function OpenDirections(p: { project: Project }) {
  const all = useRead("directions.list", { project: p.project.id }).data;
  const [last] = all?.earlier.filter((d) => d.state === "agreed") ?? [];
  if (all?.open.length === 0 && last?.kind === "stop" && p.project.state === "paused")
    return (
      <p className="ticket-meta">
        <span>{t("Work on it was stopped.")}</span> <By of={last.by} /> <Time at={last.at} /> <Link to={`/plans/d/${last.id}`}>{t("What became of it")}</Link>
      </p>
    );
  return all?.open.map((d) => (
    <Notice key={d.direction.id} title={d.direction.state === "partly" ? t("Part of a change of direction waits") : t("Someone wants to change the direction")}>
      <p>
        <Link to={`/plans/d/${d.direction.id}`}>{directionTitle(d.direction.kind, d.project)}</Link> <By of={d.direction.by} /> <Time at={d.direction.at} />
      </p>
    </Notice>
  ));
}
/** Every version of a goal, with who changed it and why. */
export function EarlierGoals(p: { project: string }) {
  const all = useRead("directions.list", { project: p.project }).data;
  const stops = (all?.earlier ?? []).filter((d) => d.kind !== "new_goal" && d.state === "agreed");
  const goals = all?.goals ?? [];
  if (goals.length < 2 && stops.length === 0) return null;
  const lines = [
    ...goals.map((g) => ({ key: `g${g.seq}`, at: g.at, by: g.by, why: g.why, direction: g.direction, what: <Said text={g.goal || t("No goal")} /> })),
    ...stops.map((d) => ({ key: d.id, at: d.at, by: d.by, why: d.why, direction: d.id, what: <p>{kinds[d.kind].mark}</p> })),
  ].sort((a, b) => b.at - a.at);
  return (
    <Section title={t("How the goal changed")} folded note={plural(lines.length - 1, { one: "{n} time", other: "{n} times" })}>
      <ol className="goal-versions">
        {lines.map((l) => (
          <li key={l.key}>
            <header className="small">
              <By of={l.by} /> <Time at={l.at} /> {l.direction && <Link to={`/plans/d/${l.direction}`}>{t("What it meant")}</Link>}
            </header>
            {l.what}
            {l.why && <p className="muted">{t("Why: {reason}", { reason: l.why })}</p>}
          </li>
        ))}
      </ol>
    </Section>
  );
}
