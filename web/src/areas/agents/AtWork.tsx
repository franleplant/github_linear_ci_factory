// Who works on what (FAC-21): every agent that does something, whether Plumbline runs it or it works in
// a program elsewhere, under the goal that its work serves. Whoever cannot go on comes first.
import { useState } from "react";
import { Link } from "react-router";
import { useRead } from "../../api/client";
import type { AgentDoing, AgentNow } from "../../api/ops.gen";
import { fromServer, plural, t } from "../../text";
import { Loaded, Reference, Rows, Section, StatusMark, Time, Who, useKind } from "../../ui";

type Doing = { agent: string; work: AgentDoing };

/** How it stands, and whom it waits for. */
function Standing(p: { work: AgentDoing }) {
  const { work } = p;
  return (
    <span className="who-works-standing">
      <StatusMark mark={work.stuck ? "paused" : "half"} tone={work.stuck ? "wait" : "active"}>
        {work.asked ? t("Asked a question and waits for the answer") : fromServer(work.what)}
      </StatusMark>
      {(work.waits_for ?? []).map((m) => (
        <Who key={m} id={m} />
      ))}
      {work.at && (
        <span className="muted" dir="auto">
          {work.at}
        </span>
      )}
    </span>
  );
}

function Line(p: { doing: Doing; named: boolean }) {
  const { agent, work } = p.doing;
  // What was asked is where someone can do something about it.
  const { kind, id } = useKind(work.asked ?? work.about);
  const title = (
    <span className="name" dir="auto">
      {work.title ?? id}
    </span>
  );
  return (
    <li className="row who-works-row" data-named={p.named}>
      {p.named && (
        <span className="who-works-who">
          <Who id={agent} />
        </span>
      )}
      {kind ? (
        <Link className="row-main" to={kind.to(id)}>
          {title}
        </Link>
      ) : (
        <span className="row-main">{title}</span>
      )}
      <Standing work={work} />
      <span className="who-works-age muted">
        <Time at={work.since} style="age" />
      </span>
    </li>
  );
}

/** The first of them, and the others once someone asks. Those that are stuck are the first. */
function Some(p: { label: string; items: Doing[] }) {
  const [all, setAll] = useState(false);
  const FIRST = 8;
  const shown = all ? p.items : p.items.slice(0, FIRST);
  return (
    <>
      <Rows label={p.label}>
        {shown.map((d) => (
          <Line key={`${d.agent} ${d.work.about}`} doing={d} named />
        ))}
      </Rows>
      {shown.length < p.items.length && (
        <button type="button" className="button quiet" onClick={() => setAll(true)}>
          {plural(p.items.length - shown.length, { one: "Show {n} more", other: "Show {n} more" })}
        </button>
      )}
    </>
  );
}

function byGoal(agents: AgentNow[]): [string, Doing[]][] {
  const goals = new Map<string, Doing[]>();
  for (const { agent, work } of agents) for (const w of work) goals.set(w.goal ?? "", [...(goals.get(w.goal ?? "") ?? []), { agent, work: w }]);
  const stuck = (d: Doing) => (d.work.stuck ? 0 : 1);
  for (const all of goals.values()) all.sort((a, b) => stuck(a) - stuck(b) || a.work.since - b.work.since);
  const waiting = (all: Doing[]) => all.filter((d) => d.work.stuck).length;
  // Where most is stuck first, and what serves no goal last.
  return [...goals].sort(([a, x], [b, y]) => Number(a === "") - Number(b === "") || waiting(y) - waiting(x) || y.length - x.length || a.localeCompare(b));
}

/** On the first page of the area. */
export function WhoDoesWhat() {
  const read = useRead("home.agents", {});
  return (
    <Loaded read={read}>
      {({ agents, others }) => {
        const stuck = agents.filter((a) => a.work.some((w) => w.stuck)).length;
        const facts = [plural(agents.length, { one: "{n} agent at work", other: "{n} agents at work" }), stuck > 0 && plural(stuck, { one: "{n} cannot go on", other: "{n} cannot go on" })].filter(Boolean).join(" · ");
        return (
          <Section title={t("Who works on what")} actions={others > 0 && <Link to="/agents/all">{plural(others, { one: "{n} more agent with nothing on record", other: "{n} more agents with nothing on record" })}</Link>}>
            {agents.length === 0 ? <p className="muted">{t("No work of an agent that you can see is on record. Give one a ticket, or let a workflow start one.")}</p> : <p className="muted">{facts}</p>}
            <div className="who-works">
              {byGoal(agents).map(([goal, items]) => (
                <section key={goal}>
                  <h3>{goal ? <Reference subject={goal} plain /> : t("For no goal")}</h3>
                  <Some label={goal ? t("Work for a goal") : t("For no goal")} items={items} />
                </section>
              ))}
            </div>
          </Section>
        );
      }}
    </Loaded>
  );
}

/** What each agent is doing, by its identifier, for a list of agents. */
export function useAtWork(): Map<string, AgentDoing[]> | undefined {
  const read = useRead("home.agents", {}).data;
  return read && new Map(read.agents.map((a) => [a.agent, a.work]));
}
/** At the end of an agent's row. What an agent does in a program elsewhere is known only as far as it is recorded here. */
export function DoingNow(p: { work: AgentDoing[] | undefined; outside: boolean }) {
  const first = p.work?.[0];
  if (!first) return <span className="muted small">{p.outside ? t("Nothing on record") : t("Nothing now")}</span>;
  return (
    <StatusMark mark={first.stuck ? "paused" : "half"} tone={first.stuck ? "wait" : "active"}>
      {first.stuck ? t("Cannot go on") : t("At work")}
    </StatusMark>
  );
}

/** On the page of one agent. */
export function WorkOf(p: { agent: string }) {
  const read = useRead("home.agents", { agent: p.agent });
  return (
    <Section title={t("What it is doing now")}>
      <Loaded read={read} empty={(x) => x.agents.length === 0 && <p className="muted">{t("Nothing that you can see is on record.")}</p>}>
        {(x) => (
          <Rows label={t("What it is doing now")}>
            {x.agents.flatMap(({ agent, work }) => work.map((w) => <Line key={w.about} doing={{ agent, work: w }} named={false} />))}
          </Rows>
        )}
      </Loaded>
    </Section>
  );
}
