// Who works on what (FAC-21): every agent that does something, whether Plumbline runs it or it works in
// a program elsewhere. Whoever cannot go on comes first, then whoever fell silent, then the rest by goal.
import { useState } from "react";
import { Link } from "react-router";
import { useRead } from "../../api/client";
import type { AgentDoing } from "../../api/ops.gen";
import { fromServer, inOrder, number, plural, rich, t } from "../../text";
import { Loaded, Peek, Reference, Rows, Section, StatusMark, Time, Who, useGlance, useKind, useMembers, usePrefs } from "../../ui";
import { ComesNext, WithoutWork } from "./Free";

type Doing = { agent: string; work: AgentDoing };

/** How it stands, and whom it waits for. */
function Standing(p: { work: AgentDoing }) {
  const { work } = p;
  const halts = work.stuck || work.quiet_since != null;
  const asks = work.asked?.startsWith("decision:") ?? false;
  const [first, ...others] = work.waits_for ?? [];
  // What it is at says more than that it works, and how much is done says whether it gets somewhere.
  const at = !halts && !asks && !work.needs ? work.at : undefined;
  return (
    <span className="who-works-standing">
      <StatusMark mark={work.stuck ? "paused" : halts ? "dashed" : "half"} tone={halts ? "wait" : "active"}>
        {asks ? first ? rich("Asked {who}", { who: <Who key="who" id={first} /> }) : t("Asked a question") : work.needs ? fromServer(work.needs) : work.quiet_since != null ? t("Not heard from since") : at ? <span dir="auto">{at}</span> : fromServer(work.what)}
      </StatusMark>
      {(asks ? others : (work.waits_for ?? [])).map((m) => (
        <Who key={m} id={m} />
      ))}
      {work.at && !at && (
        <span className="muted" dir="auto">
          {work.at}
        </span>
      )}
      {work.plan && <span className="muted">{t("{done} of {parts} done", work.plan)}</span>}
    </span>
  );
}

/** One piece of work. Outside the list of its goal, `goal` says what that is. */
function Line(p: { doing: Doing; named?: boolean; goal?: boolean; noted?: boolean; brief?: boolean; said?: boolean }) {
  const { agent, work } = p.doing;
  const { full } = usePrefs();
  const own = `${useMembers().get(agent)?.name}: `;
  // In a short list, only what is not as it should be is said, unless the line above said it for all of them.
  const plain = p.brief === true && (p.said === true || (!work.stuck && work.quiet_since == null));
  // What was asked is where someone can do something about it.
  const { kind, id } = useKind(work.asked ?? work.about);
  const title = (
    <span className="name" dir="auto">
      {/* Its name stands before it already. */}
      {(p.named && work.title?.startsWith(own) ? work.title.slice(own.length) : work.title) ?? id}
    </span>
  );
  return (
    <li className="row who-works-row" data-named={p.named ?? false} data-plain={plain}>
      {p.named && (
        <span className="who-works-who">
          <Who id={agent} />
        </span>
      )}
      <span className="who-works-what">
        {kind ? (
          <Link className="row-main" to={kind.to(id)}>
            {title}
          </Link>
        ) : (
          <span className="row-main">{title}</span>
        )}
        {full && p.goal && work.goal && (
          <span className="small muted">
            <GoalName goal={work.goal} />
          </span>
        )}
        {full && p.noted && work.noted && (
          <span className="small muted" dir="auto">
            {work.noted}
          </span>
        )}
      </span>
      {!plain && <Standing work={work} />}
      <span className="who-works-age muted">
        <Time at={work.quiet_since ?? work.since} style="age" />
      </span>
      {!full && ((p.goal && work.goal) || (p.noted && work.noted)) && (
        <Peek>
          {p.noted && work.noted && <span dir="auto">{work.noted}</span>}
          {p.goal && work.goal && (
            <span className="muted">
              <GoalName goal={work.goal} />
            </span>
          )}
        </Peek>
      )}
    </li>
  );
}

/** The first of them, and the others once someone asks. */
function Some(p: { label: string; items: Doing[]; goal?: boolean; noted?: boolean; brief?: boolean; said?: boolean }) {
  const [all, setAll] = useState(false);
  const FIRST = 8;
  const shown = all ? p.items : p.items.slice(0, FIRST);
  return (
    <>
      <Rows label={p.label}>
        {shown.map((d) => (
          <Line key={`${d.agent} ${d.work.about}`} doing={d} named goal={p.goal ?? false} noted={p.noted ?? false} brief={p.brief ?? false} said={p.said ?? false} />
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

const longest = (a: Doing, b: Doing) => (a.work.quiet_since ?? a.work.since) - (b.work.quiet_since ?? b.work.since);
const agentsIn = (items: Doing[]) => new Set(items.map((d) => d.agent)).size;

/** What several of them wrote in the same words is one trouble, which one person may be able to end. */
function bySaying(items: Doing[]): { same: [string, Doing[]][]; rest: Doing[] } {
  const said = new Map<string, Doing[]>();
  for (const d of items) if (d.work.noted) said.set(d.work.noted, [...(said.get(d.work.noted) ?? []), d]);
  const same = [...said].filter(([, all]) => agentsIn(all) > 1).sort(([, a], [, b]) => b.length - a.length);
  const taken = new Set(same.flatMap(([, all]) => all));
  return { same, rest: items.filter((d) => !taken.has(d)) };
}

/** What several silent agents wrote in the same words before nothing more was heard from them. */
export function useSharedObstacles(): { words: string; agents: number; last: AgentDoing }[] {
  const agents = useRead("home.agents", {}).data?.agents ?? [];
  const quiet = agents.flatMap(({ agent, work }) => work.filter((w) => !w.stuck && w.quiet_since != null).map((w) => ({ agent, work: w })));
  return bySaying(quiet.sort(longest)).same.flatMap(([words, items]) => {
    const last = items.at(-1);
    return last ? [{ words, agents: agentsIn(items), last: last.work }] : [];
  });
}

function byGoal(all: Doing[]): [string, Doing[]][] {
  const goals = new Map<string, Doing[]>();
  for (const d of all) goals.set(d.work.goal ?? "", [...(goals.get(d.work.goal ?? "") ?? []), d]);
  // Where most is going on first, and what serves no goal last.
  return [...goals].sort(([a, x], [b, y]) => Number(a === "") - Number(b === "") || y.length - x.length || inOrder(a, b));
}

function GoalName(p: { goal: string }) {
  return <bdi>{useGlance(p.goal).data?.title ?? t("A goal")}</bdi>;
}

/** A goal on one line, with who works for it, and the way to it, one press away. */
function Goal(p: { goal: string; items: Doing[]; open: boolean }) {
  return (
    <details className="who-works-goal" open={p.open}>
      <summary>
        <strong>{p.goal ? <GoalName goal={p.goal} /> : t("For no goal")}</strong>
        <span className="muted small">{plural(agentsIn(p.items), { one: "{n} agent", other: "{n} agents" })}</span>
      </summary>
      {p.goal && (
        <div className="connected">
          <Reference subject={p.goal} plain />
        </div>
      )}
      <Some label={p.goal ? t("Work for a goal") : t("For no goal")} items={p.items} />
    </details>
  );
}

type Cause = { needs: string; items: Doing[] };

/** What waits for the same thing is one line, however many agents it is. */
function byNeed(items: Doing[]): Cause[] {
  const causes = new Map<string, Cause>();
  for (const d of items) {
    const needs = d.work.needs ?? "";
    const key = [needs, ...(d.work.waits_for ?? [])].join(" ");
    const cause = causes.get(key) ?? { needs, items: [] };
    cause.items.push(d);
    causes.set(key, cause);
  }
  // What one step helps most of them with first, and what the same person has to do together.
  const whom = (c: Cause) => c.items[0]?.work.waits_for?.[0] ?? "";
  return [...causes.values()].sort((a, b) => agentsIn(b.items) - agentsIn(a.items) || inOrder(whom(a), whom(b)));
}

/** Where all of them are answered in one step, if that is in the inbox of whoever looks. */
function useAnswer(items: Doing[]): string | undefined {
  const needs = useRead("home.show", {}).data?.needs ?? [];
  const asked = new Set(items.map((d) => d.work.asked));
  const need = needs.find((n) => [n.about, ...(n.same ?? []).map((s) => s.about)].some((x) => asked.has(x)));
  return need && `/home?need=${encodeURIComponent(`${need.kind}-${need.about}`)}`;
}

function NeedLine(p: { cause: Cause; yours: boolean }) {
  const { needs, items } = p.cause;
  const answer = useAnswer(items);
  const [first] = items;
  const { kind, id } = useKind(first?.work.asked ?? first?.work.about ?? "");
  if (!first) return null;
  const n = agentsIn(items);
  const to = p.yours && answer ? answer : items.length === 1 ? kind?.to(id) : undefined;
  const who = n === 1 ? <Who id={first.agent} /> : plural(n, { one: "{n} agent", other: "{n} agents" });
  const others = p.yours ? [] : (first.work.waits_for ?? []);
  const name = (
    <span className="name" dir="auto">
      {fromServer(needs)}
    </span>
  );
  const rest = (
    <>
      <span className="who-needs-who small muted">{who}</span>
      {others.length > 0 && (
        <span className="who-needs-for small">
          {others.slice(0, 2).map((m) => (
            <Who key={m} id={m} />
          ))}
        </span>
      )}
      <span className="who-works-age muted">
        <Time at={first.work.since} style="age" />
      </span>
    </>
  );
  if (!to)
    return (
      <li className="row who-needs-many">
        <details className="who-works-goal">
          <summary className="who-needs-row">
            {name}
            {rest}
          </summary>
          <Some label={fromServer(needs)} items={items} brief said />
        </details>
      </li>
    );
  return (
    <li className="row who-needs-row">
      <Link className="row-main" to={to}>
        {name}
      </Link>
      {rest}
      <Peek>
        {items.slice(0, 8).map((d) => (
          <span key={`${d.agent} ${d.work.about}`} dir="auto">
            {d.work.title}
          </span>
        ))}
        {n === 1 && first.work.goal && (
          <span className="muted">
            <GoalName goal={first.work.goal} />
          </span>
        )}
      </Peek>
    </li>
  );
}

/** What agents cannot go on without: first what the reader can give them, then what others have to. */
function Waiting(p: { items: Doing[] }) {
  const mine = p.items.filter((d) => d.work.for_you);
  const theirs = p.items.filter((d) => !d.work.for_you);
  const part = (title: string, items: Doing[], yours: boolean) =>
    items.length > 0 && (
      <Section title={title} {...(yours || mine.length === 0 ? {} : { folded: true })} note={plural(agentsIn(items), { one: "{n} agent", other: "{n} agents" })}>
        <Rows label={title}>
          {byNeed(items).map((c) => (
            <NeedLine key={`${c.needs} ${c.items[0]?.agent}`} cause={c} yours={yours} />
          ))}
        </Rows>
      </Section>
    );
  return (
    <>
      {part(t("Waiting for you"), mine, true)}
      {part(t("Waiting for others"), theirs, false)}
    </>
  );
}

/** Work that does not go on, with what several of them say alike first. */
function Halted(p: { title: string; about?: string; folded?: boolean; items: Doing[]; said: (agents: number) => string }) {
  const { same, rest } = bySaying(p.items);
  return (
    <Section title={p.title} {...(p.folded ? { folded: true } : {})} about={p.about} note={number(agentsIn(p.items))}>
            {same.map(([words, items]) => (
        <details key={words} className="who-works-goal">
          <summary>
            <q dir="auto">{words}</q>
            <span className="muted small">{p.said(agentsIn(items))}</span>
          </summary>
          <Some label={t("Agents that say the same")} items={items} goal />
        </details>
      ))}
      {rest.length > 0 && <Some label={p.title} items={rest} goal noted />}
    </Section>
  );
}

/** On the first page of the area. What does not go on comes first, whichever goal it is for. */
export function WhoDoesWhat() {
  const read = useRead("home.agents", {});
  return (
    <Loaded read={read}>
      {({ agents, others }) => {
        const all = agents.flatMap(({ agent, work }) => work.map((w) => ({ agent, work: w }))).sort(longest);
        const stuck = all.filter((d) => d.work.stuck || d.work.needs);
        const stopped = stuck.filter((d) => !d.work.needs);
        const quiet = all.filter((d) => !stuck.includes(d) && d.work.quiet_since != null);
        const rests = all.filter((d) => !stuck.includes(d) && !quiet.includes(d) && d.work.rests);
        const going = all.filter((d) => !stuck.includes(d) && !quiet.includes(d) && !d.work.rests);
        // So few that nobody has to choose what to look at.
        const FEW = 12;
        return (
          <>
            {all.length === 0 && <p className="muted">{t("No work of an agent that you can see is on record. Give one a ticket, or let a workflow start one.")}</p>}
            <div className="who-works">
              <Waiting items={stuck.filter((d) => d.work.needs)} />
              {stopped.length > 0 && <Halted title={t("Cannot go on")} items={stopped} said={(n) => plural(n, { one: "{n} agent asks this", other: "{n} agents ask this" })} />}
              {quiet.length > 0 && (
                <Halted title={t("Not heard from for hours")} folded about={t("They have a ticket, or had one until their hold ran out, and nothing they did since is on record. Others can take a ticket whose hold ran out.")} items={quiet} said={(n) => plural(n, { one: "{n} agent wrote this", other: "{n} agents wrote this" })} />
              )}
              <ComesNext />
              <WithoutWork />
              {going.length > 0 && (
                <Section title={t("At work")} folded={stuck.length + quiet.length + rests.length + others > 0} note={number(agentsIn(going))}>
                  {byGoal(going).map(([goal, items]) => (
                    <Goal key={goal} goal={goal} items={items} open={going.length <= FEW} />
                  ))}
                </Section>
              )}
              {rests.length > 0 && (
                <Section title={t("Done, and waits for a look")} folded about={t("The agents have done their part of it, and can take something else.")} note={number(rests.length)}>
                  <Some label={t("Done, and waits for a look")} items={rests} goal />
                </Section>
              )}
            </div>
          </>
        );
      }}
    </Loaded>
  );
}

/** On the page of a team: what its agents do, before anyone opens one. */
export function WorkIn(p: { agents: string[] }) {
  const all = useRead("home.agents", {}, p.agents.length > 0).data?.agents.filter((a) => p.agents.includes(a.agent)) ?? [];
  if (all.length === 0) return null;
  const works = all.flatMap(({ agent, work }) => work.map((w) => ({ agent, work: w })));
  // Whoever cannot go on comes first.
  const halts = (d: Doing) => Number(d.work.stuck || d.work.quiet_since != null);
  return (
    <Section title={t("What its agents do")}>
      <Some label={t("What its agents do")} items={works.sort((a, b) => halts(b) - halts(a) || longest(a, b))} brief />
    </Section>
  );
}

/** How one agent stands. What an agent does in a program elsewhere is known only as far as it is recorded here. */
export function DoingNow(p: { work: AgentDoing[] | undefined; outside: boolean; /** When its program last connected. */ connected?: number | null | undefined }) {
  const first = p.work?.find((w) => !w.rests) ?? p.work?.[0];
  if (!first && p.outside && p.connected) return <span className="muted small">{rich("Last connected {when}", { when: <Time key="when" at={p.connected} /> })}</span>;
  if (!first) return <span className="muted small">{p.outside ? t("No open work on record") : t("Nothing now")}</span>;
  if (first.rests) return <span className="muted small">{t("Its work waits for a look")}</span>;
  return (
    <StatusMark mark={first.stuck ? "paused" : first.quiet_since != null ? "dashed" : "half"} tone={first.stuck || first.quiet_since != null ? "wait" : "active"}>
      {first.stuck ? t("Cannot go on") : first.quiet_since != null ? t("Not heard from for hours") : t("At work")}
    </StatusMark>
  );
}

/** On the page of one agent. */
export function WorkOf(p: { agent: string }) {
  const read = useRead("home.agents", { agent: p.agent });
  // The state under its name says so already.
  if (read.data?.agents.length === 0) return null;
  return (
    <Section title={t("What it is doing now")}>
      <Loaded read={read}>
        {(x) => (
          <Rows label={t("What it is doing now")}>
            {x.agents.flatMap(({ agent, work }) => work.map((w) => <Line key={w.about} doing={{ agent, work: w }} noted />))}
          </Rows>
        )}
      </Loaded>
    </Section>
  );
}
