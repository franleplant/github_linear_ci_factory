// Agents without open work, by team, why that is, and the one step that ends it (FAC-21). Someone who
// answers for many would otherwise find out only by opening each of them.
import { useState } from "react";
import { Link } from "react-router";
import { useRead } from "../../api/client";
import type { FreeRoot, FreeTeam, KeptOnTeam, MoreReady, Ops } from "../../api/ops.gen";
import { clock, number, plural, rich, shortDate, t } from "../../text";
import { Act, CheckField, FormButton, Peek, Reference, Rows, Section, TextField, Time, Who, toast, useMembers, useTeams } from "../../ui";
import { NewTicket } from "../tickets/NewTicket";
import { GiveTo } from "../tickets/Give";
import { NobodyCan, NotForIt } from "./Skills";

const agentsOf = (n: number) => plural(n, { one: "{n} agent", other: "{n} agents" });

type FreeAgents = Ops["tickets.free_agents"]["output"];

/** What keeps its agents from working, in one sentence. */
function Why(p: { team: FreeTeam }) {
  const x = p.team;
  const [first] = x.first;
  switch (x.why) {
    case "ready":
      if (x.stopped_at === x.ready_count) return plural(x.ready_count, { one: "{n} ticket is left, which an agent stopped at", other: "{n} tickets are left, which agents stopped at" });
      if (x.stopped_at) return plural(x.ready_count, { one: "{n} ticket is ready.", other: "{n} tickets are ready. Agents stopped at {stopped} of them" }, { stopped: number(x.stopped_at) });
      return plural(x.ready_count, { one: "{n} ticket is ready, and nobody took it", other: "{n} tickets are ready, and nobody took them" });
    case "waits":
      return (
        <>
          {plural(x.waiting, { one: "{n} ticket waits.", other: "{n} tickets wait." })} {first ? <First root={first} /> : t("What comes first is in a place that you cannot see.")}
        </>
      );
    case "paused":
      return t("Work of agents is paused there");
    case "put_off":
      return x.until == null ? plural(x.put_off, { one: "{n} ticket is put off", other: "{n} tickets are put off" }) : t("The rest is put off, the first until {day}", { day: shortDate(x.until) });
    case "not_planned":
      return plural(x.not_planned, { one: "{n} ticket is not planned yet", other: "{n} tickets are not planned yet" });
    case "taken":
      return t("Others have all its open tickets");
    case "nothing":
      return t("It has no open tickets");
  }
}

/** What has to be done first, and who has it. */
function First(p: { root: FreeRoot }) {
  const { root } = p;
  const what = <Reference key="what" subject={root.about} plain />;
  if (root.with) return <>{rich("First comes {what}, with {who}", { what, who: <Who key="who" id={root.with} /> })}</>;
  return <>{root.ready ? rich("First comes {what}, which nobody has", { what }) : rich("First comes {what}", { what })}</>;
}

/** The next morning at eight, as the browser's own field for a moment wants it. */
const morning = (): string => {
  const d = new Date();
  if (d.getHours() >= 8) d.setDate(d.getDate() + 1);
  const two = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}T08:00`;
};
/** The hour matters here, and not only the day. */
const At = (p: { at: number }) => <time dateTime={new Date(p.at).toISOString()}>{t("{day}, {time}", { day: shortDate(p.at), time: clock(p.at) })}</time>;
const Until = () => <TextField name="until" type="datetime-local" label={t("Until")} defaultValue={morning()} required />;
const untilOf = (form: FormData) => new Date(String(form.get("until"))).getTime();
const goOn = () => toast({ text: t("They go on by themselves now") });
const LEFT_OUT = () => t("They leave out tickets that an agent stopped at, those whose text came from outside, and those that ask for the same as one that someone has.");

/** Why someone should look at a ticket before an agent begins on it. */
function LookFirst(p: { of: NonNullable<FreeTeam["look_first"]>[number] }) {
  const { same_as: same, only_title, had, left_by = [] } = p.of;
  return (
    <p className="give-look small muted">
      {same ? (
        <>
          {same.with ? rich("Seems to ask for the same as one that {who} has:", { who: <Who key="who" id={same.with} /> }) : t("Seems to ask for the same as another one here:")} <Reference subject={`ticket:${same.ticket}`} plain />
        </>
      ) : had ? (
        rich("{who} had this, was heard from {when}, and may still be at it", { who: <Who key="who" id={had.holder} />, when: <Time key="when" at={had.heard} /> })
      ) : left_by.length > 0 ? (
        <>
          {plural(left_by.length, { one: "{n} agent stopped at it.", other: "{n} agents stopped at it one after the other." })} <Link to={`/tickets/t/${p.of.ticket}`}>{t("Say what is missing")}</Link>
        </>
      ) : (
        only_title && (
          <>
            {t("It is only a title.")} <Link to={`/tickets/t/${p.of.ticket}`}>{t("Say what should be done")}</Link>
          </>
        )
      )}
    </p>
  );
}

/** Giving this one out is likely in vain, so a person agrees to it first. */
const doubtful = (x: NonNullable<FreeTeam["look_first"]>[number] | undefined): boolean => Boolean(x?.same_as ?? x?.had) || (x?.left_by ?? []).length > 0;

/** Who had it before, and why they went no further: what kept one from it may keep the next from it too. */
function Stopped(p: { of: NonNullable<FreeTeam["stopped"]>[number] | undefined }) {
  if (!p.of) return null;
  const who = <Who key="who" id={p.of.agent} />;
  const why = p.of.why && <span key="why" dir="auto">{p.of.why}</span>;
  return (
    <p className="give-look small muted">
      {p.of.could_not_begin
        ? why ? rich("{who} could not begin: {why}", { who, why }) : rich("{who} could not begin", { who })
        : p.of.heard != null ? <>{rich("{who} was last heard from {when}", { who, when: <Time key="when" at={p.of.heard} /> })}{why && <>. {why}</>}</>
        : why ? rich("{who} stopped at it: {why}", { who, why }) : rich("{who} stopped at it", { who })}
    </p>
  );
}

/** Which agent gets which ticket, before anyone agrees to it. Of a goal, only its tickets. */
function GiveOut(p: { team: FreeTeam; all: FreeAgents; goal?: string }) {
  const { agents, ready } = p.team;
  const holdsUp = new Set(p.all.teams.flatMap((x) => x.first.map((f) => f.about)));
  const helps = ready[0] !== undefined && holdsUp.has(`ticket:${ready[0].id}`);
  const [on, setOn] = useState(false);
  const busy = p.all.at_work?.find((x) => x.team === p.team.team)?.agents ?? [];
  const me = useRead("access.me", {}).data?.id;
  // An agent goes on for one person in one team at a time.
  const elsewhere = (p.all.keep_on ?? []).filter((x) => x.on && (x.team !== p.team.team || x.by.member !== me));
  const goesOn = (x: KeptOnTeam) => x.agents.filter((a) => a.why == null && [...agents, ...busy].includes(a.agent)).map((a) => a.agent);
  const mayTake = elsewhere.filter((x) => x.can_stop && goesOn(x).length > 0);
  const taken = (form: FormData) => elsewhere.filter((x) => !mayTake.includes(x) || form.get("replace") === null).flatMap(goesOn);
  // The server says who gets which, so that each gets one that it can do.
  const pairs = (p.team.gives ?? []).flatMap((g) => {
    const ticket = ready.find((x) => x.id === g.ticket);
    return ticket ? [{ agent: g.agent, ticket, look: p.team.look_first?.find((x) => x.ticket === g.ticket) }] : [];
  });
  // What needs a look is not far down in a long list.
  pairs.sort((a, b) => Number(doubtful(b.look)) - Number(doubtful(a.look)) || Number(Boolean(b.look)) - Number(Boolean(a.look)));
  const stopped = (ticket: string) => p.team.stopped?.find((x) => x.ticket === ticket);
  const over = (p.all.ready_count ?? 0) - pairs.length;
  const others = agents.filter((a) => !pairs.some((x) => x.agent === a));
  const picked = (form: FormData) => pairs.filter((x) => form.get(x.ticket.id) !== null);
  return (
    <FormButton
      op={on ? "tickets.keep_on" : "tickets.give_out"}
      label={t("Give out tickets")}
      submit={t("Give out")}
      about={p.goal ?? p.team.team}
      input={(form) =>
        on
          ? {
              team: p.team.team,
              agents: [...picked(form).map((x) => x.agent), ...others, ...busy].filter((a) => !taken(form).includes(a)),
              until: untilOf(form),
              replace: form.get("replace") !== null,
              first: picked(form)
                .filter((x) => !taken(form).includes(x.agent))
                .map((x) => ({ agent: x.agent, ticket: x.ticket.id })),
            }
          : { to: picked(form).map((x) => ({ agent: x.agent, ticket: x.ticket.id })) }
      }
      onDone={(out) =>
        !("given" in out) ? goOn() : toast({ text: out.left.length > 0 ? plural(out.left.length, { one: "Given out, except {n} that someone else took", other: "Given out, except {n} that others took" }) : plural(out.given.length, { one: "{n} ticket given out", other: "{n} tickets given out" }) })
      }
    >
      <ul className="give-out">
        {pairs.map(({ agent, ticket, look }) => (
          <li key={ticket.id}>
            <label>
              <input type="checkbox" name={ticket.id} defaultChecked={!doubtful(look) && !stopped(ticket.id)?.could_not_begin} />
              <Who id={agent} />
              <span dir="auto">{ticket.title}</span>
            </label>
            {look && <LookFirst of={look} />}
            {/* That it may still be at it says so already. */}
            {p.goal && !look?.had && <Stopped of={stopped(ticket.id)} />}
          </li>
        ))}
      </ul>
      {/* They would go on with whatever the team has, and not only with this goal. */}
      {!p.goal && <CheckField name="on" label={t("Then go on with the next ones")} defaultChecked={on} onChange={setOn} />}
      {on && <Until />}
      {on && mayTake.length > 0 && (
        <CheckField
          name="replace"
          label={plural(new Set(mayTake.flatMap(goesOn)).size, { one: "Also take {n} agent that already goes on for someone", other: "Also take {n} agents that already go on for someone" })}
          tell={
            <>
              {mayTake.map((x) => (
                <span key={`${x.team} ${x.at}`}>{rich("{who} set it, until {until}.", { who: <Who key="who" id={x.by.member} />, until: <At key="until" at={x.until} /> })} </span>
              ))}
              {t("They are told.")}
            </>
          }
        />
      )}
      <p className="muted">
        {on ? (
          <>
            {busy.length > 0 && <>{plural(busy.length, { one: "{n} agent that is at work now goes on too.", other: "{n} agents that are at work now go on too." })} </>}
            {t("The tickets above go out first. After that, tickets that an agent stopped at, those whose text came from outside, and those that ask for the same as one that someone has are left out.")}
          </>
        ) : (
          <>
        {pairs.some((x) => x.look) ? t("Those that need a look come first, then the most urgent.") : helps ? t("What other teams wait for comes first, then the most urgent.") : t("The most urgent first.")} {t("Agents that Plumbline runs begin at once. Others get it when they next ask for work.")}
        {others.length > 0 && <> {plural(others.length, { one: "For {n} agent nothing is left.", other: "For {n} agents nothing is left." })}</>}
        {p.goal && over > 0 && <> {plural(over, { one: "{n} more ticket stays as it is, because no agent is free that can do it.", other: "{n} more tickets stay as they are, because no agent is free that can do them." })}</>}
          </>
        )}
      </p>
    </FormButton>
  );
}

/** On the page of a goal: who is free takes its tickets, also those that an agent stopped at, in one step. */
export function GiveOutOfGoal(p: { project: string }) {
  const all = useRead("tickets.free_agents", { project: p.project }).data;
  const [first, ...rest] = (all?.teams ?? []).filter((x) => x.can_give && (x.gives ?? []).length > 0);
  if (!all || !first) return null;
  // Whoever gives them out thinks of the goal, and not of whose team each ticket is in.
  const both = <T,>(of: (x: FreeTeam) => T[] | undefined): T[] => [first, ...rest].flatMap((x) => of(x) ?? []);
  const team: FreeTeam = {
    ...first,
    agents: both((x) => x.agents),
    ready: both((x) => x.ready),
    gives: both((x) => x.gives),
    stopped: both((x) => x.stopped),
    look_first: both((x) => x.look_first),
  };
  return <GiveOut team={team} all={all} goal={`project:${p.project}`} />;
}

/** The one step that gives them something to do, where there is one. */
function Step(p: { team: FreeTeam; all: FreeAgents }) {
  const x = p.team;
  const members = useMembers();
  if (x.why === "ready") return x.can_give && (x.gives ?? []).length > 0 ? <GiveOut team={x} all={p.all} /> : null;
  if (x.why === "nothing") return x.can_give ? <NewTicket team={x.team} stay /> : null;
  if (x.why === "not_planned")
    return (
      <Link className="button" to={`/tickets/${x.team}/backlog`}>
        {t("Look at the backlog")}
      </Link>
    );
  const [first] = x.first;
  const there = p.all.teams.find((o) => o.team === first?.team);
  if (x.why !== "waits" || !first?.ready || !there?.can_give) return null;
  return <GiveTo quiet ticket={first.about.slice("ticket:".length)} agents={there.agents.map((id) => ({ id, name: members.get(id)?.name ?? id }))} />;
}

function TeamRow(p: { team: FreeTeam; all: FreeAgents }) {
  const teams = useTeams();
  const x = p.team;
  return (
    <li className="row free-row">
      <span className="free-who">
        <Link className="row-main" to="/agents/all?by=team&state=idle">
          <span className="name">
            <bdi>{teams.get(x.team) ?? x.team}</bdi>
          </span>
        </Link>
        <span className="small muted">{agentsOf(x.agents.length)}</span>
      </span>
      <span className="free-why">
        <Why team={x} />
        {x.can_give && (x.suits_none_count ?? 0) > 0 && (
          <>
            <br />
            <NobodyCan team={x} />
          </>
        )}
      </span>
      <span className="free-step">
        <Step team={x} all={p.all} />
      </span>
      <Names ids={x.agents} />
    </li>
  );
}
function Names(p: { ids: string[] }) {
  const FEW = 12;
  return (
    <Peek>
      {p.ids.slice(0, FEW).map((id) => (
        <Who key={id} id={id} />
      ))}
      {p.ids.length > FEW && <span className="muted">{t("and {n} more", { n: number(p.ids.length - FEW) })}</span>}
    </Peek>
  );
}

/** Agents that take the next ticket by themselves, and what came of it. */
function GoesOn(p: { of: KeptOnTeam }) {
  const x = p.of;
  const teams = useTeams();
  const sum = (key: "took" | "done" | "left") => x.agents.reduce((n, a) => n + a[key], 0);
  const until = <At key="until" at={x.until} />;
  const stuck = x.agents.filter((a) => a.why === "stuck").length;
  return (
    <li className="row free-row">
      <span className="free-who">
        <Link className="row-main" to={`/tickets/${x.team}`}>
          <span className="name">
            <bdi>{teams.get(x.team) ?? x.team}</bdi>
          </span>
        </Link>
        <span className="small muted">{agentsOf(x.agents.length)}</span>
      </span>
      <span className="free-why">
        {x.on ? rich("Go on by themselves until {until}", { until }) : x.agents.every((a) => a.why === "replaced") ? t("Went on by themselves, until someone else took them over") : t("Went on by themselves, which is over")}
        <br />
        <span className="small muted">
          {[
            t("{n} taken", { n: number(sum("took")) }),
            t("{n} done", { n: number(sum("done")) }),
            ...(sum("left") > 0 ? [t("{n} given up", { n: number(sum("left")) })] : []),
            ...(stuck > 0 ? [plural(stuck, { one: "{n} agent gave up two in a row and takes no more", other: "{n} agents gave up two in a row and take no more" })] : []),
          ].join(" · ")}
        </span>
      </span>
      <span className="free-step">{x.on && x.can_stop && <Act op="tickets.keep_on_no_more" input={{ team: x.team }} label={t("Stop")} done={t("They finish what they are at, and take no more")} />}</span>
      <Peek>
        {x.agents.slice(0, 12).map((a) => (
          <span key={a.agent}>
            <Who id={a.agent} /> <span className="muted">{t("{done} of {took} done", { done: number(a.done), took: number(a.took) })}</span>
          </span>
        ))}
      </Peek>
    </li>
  );
}
/** All agents of the team are at work, and there is more to do after that. */
function More(p: { of: MoreReady }) {
  const x = p.of;
  const teams = useTeams();
  return (
    <li className="row free-row">
      <span className="free-who">
        <Link className="row-main" to={`/tickets/${x.team}`}>
          <span className="name">
            <bdi>{teams.get(x.team) ?? x.team}</bdi>
          </span>
        </Link>
        <span className="small muted">{agentsOf(x.agents.length)}</span>
      </span>
      <span className="free-why">{plural(x.ready_count, { one: "{n} more ticket is ready", other: "{n} more tickets are ready" })}</span>
      <span className="free-step">
        <FormButton op="tickets.keep_on" label={t("Let them go on")} submit={t("Let them go on")} about={x.team} input={(form) => ({ team: x.team, agents: x.agents, until: untilOf(form) })} onDone={goOn}>
          <Until />
          <p className="muted">
            {t("Whoever is free takes the next ticket, the most urgent first.")} {LEFT_OUT()}
          </p>
        </FormButton>
      </span>
      <Names ids={x.agents} />
    </li>
  );
}
/** What agents do once they are free, without anyone there to give it to them. */
export function ComesNext() {
  const all = useRead("tickets.free_agents", {}).data;
  const on = all?.keep_on ?? [];
  // Where some are free, giving out tickets takes the others along.
  const more = (all?.at_work ?? []).filter((x) => x.can_give && !all?.teams.some((o) => o.team === x.team && o.can_give));
  if (on.length + more.length === 0) return null;
  return (
    <Section title={t("What comes next")}>
      <Rows label={t("What comes next")}>
        {on.map((x) => (
          <GoesOn key={`${x.team} ${x.at}`} of={x} />
        ))}
        {more.map((x) => (
          <More key={x.team} of={x} />
        ))}
      </Rows>
    </Section>
  );
}

/** On the first page of the area: who could work and does not. */
export function WithoutWork() {
  const all = useRead("tickets.free_agents", {}).data;
  const [every, setEvery] = useState(false);
  if (!all || all.agents === 0) return null;
  const { teams, not_begun: given, no_team } = all;
  // Those where the reader can give out tickets come first, and of them those that could begin.
  const FIRST = 6;
  const shown = every ? teams : teams.slice(0, FIRST);
  return (
    <Section title={t("Free for work")} note={number(all.agents)} about={t("Agents without work, and those whose work only waits for a look. What a program elsewhere does without saying so here is not known.")}>
      <Rows label={t("Free for work")}>
        {shown.map((x) => (
          <TeamRow key={x.team} team={x} all={all} />
        ))}
        {no_team.length > 0 && (
          <li className="row free-row">
            <span className="free-who">
              <Link className="row-main" to="/agents/all?by=team">
                <span className="name">{t("In no team")}</span>
              </Link>
              <span className="small muted">{agentsOf(no_team.length)}</span>
            </span>
            <span className="free-why">{t("They cannot change the tickets of any team")}</span>
            <span className="free-step" />
            <Names ids={no_team} />
          </li>
        )}
      </Rows>
      {shown.length < teams.length && (
        <button type="button" className="button quiet" onClick={() => setEvery(true)}>
          {plural(teams.length - shown.length, { one: "Show {n} more team", other: "Show {n} more teams" })}
        </button>
      )}
      {given.length > 0 && (
        <details className="who-works-goal">
          <summary>
            <strong>{t("Have a ticket, and did not begin")}</strong>
            <span className="muted small">{agentsOf(given.length)}</span>
          </summary>
          <Rows label={t("Have a ticket, and did not begin")}>
            {given.map((x) => (
              <li key={x.agent} className="row free-row">
                <span className="free-who">
                  <Who id={x.agent} />
                </span>
                <span className="free-why">
                  <Link className="row-main" to={`/tickets/t/${x.ticket.id}`}>
                    <span className="name" dir="auto">
                      {x.ticket.title}
                    </span>
                  </Link>
                </span>
                <span className="free-step small muted">{x.ticket.ready ? <Time at={x.ticket.updated_at} style="age" /> : t("Waits")}</span>
              </li>
            ))}
          </Rows>
        </details>
      )}
    </Section>
  );
}

/** On the page of an agent: why it has nothing to do, and a ticket for it. */
export function WhyWithout(p: { agent: string }) {
  const all = useRead("tickets.free_agents", { agent: p.agent }).data;
  const at = useRead("home.agents", { agent: p.agent });
  const teams = useTeams();
  if (!all || all.agents === 0 || (!at.data && !at.error)) return null;
  const [team] = all.teams;
  const [given] = all.not_begun;
  const works = !given && (at.data?.agents ?? []).some((a) => a.work.length > 0);
  const next = team?.why === "ready" && team.can_give ? team.ready[0] : undefined;
  return (
    <Section title={works ? t("It can take more") : t("Why it has no work")}>
      <div className="free-one">
        <p>
          {given ? (
            rich("It was given {ticket} and did not begin.", { ticket: <Reference key="ticket" subject={`ticket:${given.ticket.id}`} plain /> })
          ) : team ? (
            <>
              <strong>
                <bdi>{teams.get(team.team) ?? team.team}</bdi>
              </strong>{" "}
              <Why team={team} />
              {(team.suits_none_count ?? 0) > 0 && (
                <>
                  <br />
                  <NotForIt team={team} />
                </>
              )}
            </>
          ) : (
            t("It cannot change the tickets of any team that you can see.")
          )}
        </p>
        {next && <Act op="tickets.give" input={{ ticket: next.id, agent: p.agent }} label={t("Give it the next one")} done={t("It has: {title}", { title: next.title })} />}
      </div>
    </Section>
  );
}
