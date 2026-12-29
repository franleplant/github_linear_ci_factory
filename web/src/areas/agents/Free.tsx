// Agents without open work, by team, why that is, and the one step that ends it (FAC-21). Someone who
// answers for many would otherwise find out only by opening each of them.
import { useState } from "react";
import { Link } from "react-router";
import { useRead } from "../../api/client";
import type { FreeRoot, FreeTeam, Ops } from "../../api/ops.gen";
import { number, plural, rich, shortDate, t } from "../../text";
import { Act, FormButton, Peek, Reference, Rows, Section, Time, Who, toast, useMembers, useTeams } from "../../ui";
import { NewTicket } from "../tickets/NewTicket";
import { GiveTo } from "../tickets/Give";

const agentsOf = (n: number) => plural(n, { one: "{n} agent", other: "{n} agents" });

type FreeAgents = Ops["tickets.free_agents"]["output"];

/** What keeps its agents from working, in one sentence. */
function Why(p: { team: FreeTeam }) {
  const x = p.team;
  const [first] = x.first;
  switch (x.why) {
    case "ready":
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

/** Which agent gets which ticket, before anyone agrees to it. */
function GiveOut(p: { team: FreeTeam; all: FreeAgents }) {
  const { agents, ready } = p.team;
  const holdsUp = new Set(p.all.teams.flatMap((x) => x.first.map((f) => f.about)));
  const helps = ready[0] !== undefined && holdsUp.has(`ticket:${ready[0].id}`);
  const pairs = agents.slice(0, ready.length).flatMap((agent, i) => (ready[i] ? [{ agent, ticket: ready[i] }] : []));
  return (
    <FormButton
      op="tickets.give_out"
      submit={t("Give out")}
      about={p.team.team}
      input={(form) => ({ to: pairs.filter((x) => form.get(x.ticket.id) !== null).map((x) => ({ agent: x.agent, ticket: x.ticket.id })) })}
      onDone={(out) =>
        toast({ text: out.left.length > 0 ? plural(out.left.length, { one: "Given out, except {n} that someone else took", other: "Given out, except {n} that others took" }) : plural(out.given.length, { one: "{n} ticket given out", other: "{n} tickets given out" }) })
      }
    >
      <ul className="give-out">
        {pairs.map(({ agent, ticket }) => (
          <li key={ticket.id}>
            <label>
              <input type="checkbox" name={ticket.id} defaultChecked />
              <Who id={agent} />
              <span dir="auto">{ticket.title}</span>
            </label>
          </li>
        ))}
      </ul>
      <p className="muted">
        {helps ? t("What other teams wait for comes first, then the most urgent.") : t("The most urgent first.")} {t("Agents that Plumbline runs begin at once. Others get it when they next ask for work.")}
        {agents.length > pairs.length && <> {plural(agents.length - pairs.length, { one: "For {n} agent nothing is left.", other: "For {n} agents nothing is left." })}</>}
      </p>
    </FormButton>
  );
}

/** The one step that gives them something to do, where there is one. */
function Step(p: { team: FreeTeam; all: FreeAgents }) {
  const x = p.team;
  const members = useMembers();
  if (x.why === "ready") return x.can_give ? <GiveOut team={x} all={p.all} /> : null;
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

/** On the first page of the area: who could work and does not. */
export function WithoutWork() {
  const all = useRead("tickets.free_agents", {}).data;
  const [every, setEvery] = useState(false);
  if (!all || all.agents === 0) return null;
  const { teams, not_begun: given, no_team } = all;
  // Those that could begin come first.
  const FIRST = 6;
  const shown = every ? teams : teams.slice(0, FIRST);
  return (
    <Section title={t("Without work")} note={number(all.agents)} about={t("Agents with nothing open on record. What a program elsewhere does without saying so here is not known.")}>
      <Rows label={t("Without work")}>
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
  const teams = useTeams();
  if (!all || all.agents === 0) return null;
  const [team] = all.teams;
  const [given] = all.not_begun;
  const next = team?.why === "ready" && team.can_give ? team.ready[0] : undefined;
  return (
    <Section title={t("Why it has no work")}>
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
