// Giving work to agents: a ticket, or all that a proposal says. The agent starts by itself (ACC-4, TKT-20).
import { Bot } from "lucide-react";
import { Link } from "react-router";
import { useAct, useRead } from "../../api/client";
import type { Scope } from "../../api/ops.gen";
import { inOrder, list, plural, rich, t } from "../../text";
import { Act, FormButton, Menu, Notice, Reference, TextField, Time, Who, toast, useMembers } from "../../ui";
import { isClosed } from "./state";
import type { Detail } from "./types";

/** The agents that Plumbline runs and that can do this in a team, by name. Those that are paused are left out. */
export function useAble(able: string, team: string) {
  const read = useRead("agents.list", { able, place: `team:${team}` as Scope });
  const all = (read.data?.items ?? []).filter((a) => !a.paused).map((a) => ({ id: a.member.id, name: a.member.name, about: a.about }));
  return { agents: all.sort((a, b) => inOrder(a.name, b.name)), known: read.data !== undefined };
}

/** What an agent lacks for a ticket, in a few words. */
export function lacksInShort(x: { needs?: string[]; repositories?: string[]; gave_up?: string[] }): string {
  const gave_up = x.gave_up ?? [];
  const needs = (x.needs ?? []).filter((n) => !gave_up.includes(n));
  return [...(needs.length > 0 ? [t("lacks {skills}", { skills: list(needs) })] : []), ...(gave_up.length > 0 ? [t("gave up {skills} lately", { skills: list(gave_up) })] : []), ...((x.repositories ?? []).length > 0 ? [t("cannot change its repository")] : [])].join(" · ");
}

/** One agent is one click. With more, or if it lacks something, the click asks which. Those that can do it come first, and of those whoever has the least to do. */
export function GiveTo(p: { ticket: string; agents: { id: string; name: string }[]; /** Beside others like it. */ quiet?: boolean }) {
  const give = useAct("tickets.give");
  const who = useRead("tickets.before_giving", { ticket: p.ticket }).data?.agents ?? [];
  const place = new Map(who.map((a, n) => [a.agent, n]));
  const lacks = new Map(who.map((a) => [a.agent, lacksInShort(a)]));
  const has = new Map(who.map((a) => [a.agent, a.has ?? 0]));
  const note = (id: string) => [lacks.get(id), (has.get(id) ?? 0) > 0 && plural(has.get(id) ?? 0, { one: "has {n} ticket", other: "has {n} tickets" })].filter(Boolean).join(" · ");
  const agents = [...p.agents].sort((a, b) => (place.get(a.id) ?? who.length) - (place.get(b.id) ?? who.length));
  const [first] = agents;
  if (!first) return null;
  if (agents.length === 1 && !lacks.get(first.id)) return <Act op="tickets.give" input={{ ticket: p.ticket, agent: first.id }} label={t("Give to {name}", { name: first.name })} primary={!p.quiet} />;
  return (
    <Menu
      label={t("Which agent should do it")}
      className={p.quiet ? "button" : "button primary"}
      button={
        <>
          <Bot aria-hidden="true" />
          {t("Give to an agent")}
        </>
      }
      choices={agents.map((a) => ({ name: a.name, ...(note(a.id) ? { note: note(a.id) } : {}), run: () => give.mutate({ ticket: p.ticket, agent: a.id }, { onError: (e) => toast({ text: e.refusal.message, problem: true }) }) }))}
    />
  );
}

/** An agent has it, and begins by itself or began. */
export const isGiven = (d: Detail): boolean => d.given !== null && d.given !== undefined && d.given.agent === d.ticket.assignee && !d.given.not_started && !d.given.ended;

/** Its agent says that it is done, and nobody has looked yet. */
export const isHandedIn = (d: Detail): boolean => d.given?.done === true && d.ticket.category === "in_review" && d.ticket.hold?.holder === d.given.agent;

/** Whoever had it let their hold run out without a word. Nobody has it since. */
function LastHad(p: { detail: Detail }) {
  const { given, ticket: x } = p.detail;
  // What became of giving it says the same.
  if (!x.had || x.hold || x.assignee || given?.ended) return null;
  return <p className="muted">{rich("{who} had this and last did something for it {when}", { who: <Who key="who" id={x.had.holder} />, when: <Time key="when" at={x.had.heard} /> })}</p>;
}

/** Who tried it before. Several that stopped at it say more than the last one, each with its reason, because a person has to answer them. */
export function Tried(p: { detail: Detail; canWrite: boolean }) {
  const { given: g, ticket: x } = p.detail;
  const before = useRead("tickets.before_giving", { ticket: x.id }).data;
  const left = before?.left ?? [];
  const is_free = !x.hold && (!x.assignee || (g?.ended && g.agent === x.assignee));
  if (left.length === 0 || !is_free)
    return (
      <>
        <Given detail={p.detail} why={before?.stopped?.why} />
        <LastHad detail={p.detail} />
      </>
    );
  return (
    <Notice title={plural(left.length, { one: "{n} agent stopped at this", other: "{n} agents stopped at this, one after the other" })}>
      <ul className="left-it">
        {left.map((l) => (
          <li key={l.agent}>
            <span className="ticket-meta finger">
              <Who id={l.agent} />
              {l.run ? (
                <Link to={`/workflows/run/${l.run}`}>
                  <Time at={l.at} />
                </Link>
              ) : (
                <span className="muted">
                  <Time at={l.at} />
                </span>
              )}
            </span>
            {/* Without one, it may have said none, or said it where the reader may not look. */}
            {l.why && <span dir="auto">{l.why}</span>}
          </li>
        ))}
      </ul>
      {p.canWrite && (
        <FormButton op="chat.post" label={t("Say what is missing")} submit={t("Say it")} about={`ticket:${x.id}`} input={(form) => ({ conversation: `ticket:${x.id}`, text: String(form.get("text")).trim() })}>
          <TextField name="text" label={t("What the next one has to know")} required autoFocus rows={4} />
        </FormButton>
      )}
    </Notice>
  );
}

/** What became of giving it, until the agent holds it. */
function Given(p: { detail: Detail; why?: string | null | undefined }) {
  const { given: g, ticket: x, ready } = p.detail;
  if (!g || x.hold) return null;
  // It let go of the ticket when it stopped. Why, and how far it came, is in the run and in its note.
  if (g.ended && (!x.assignee || x.assignee === g.agent) && !isClosed(x.category))
    return (
      <Notice title={g.silent ? t("Nothing was heard from the agent for hours") : t("The agent stopped before this was finished")}>
        <p className="ticket-meta finger">
          <Who id={g.agent} />
          {g.silent && <span className="muted">{t("works elsewhere, so whether it still runs cannot be seen here.")}</span>}
          {g.run && <Reference subject={`run:${g.run}`} />}
          {!g.silent && <Time at={g.ended} />}
        </p>
        {!g.silent && p.why && <p dir="auto">{p.why}</p>}
      </Notice>
    );
  if (x.assignee !== g.agent) return null;
  if (g.not_started)
    return (
      <Notice title={t("The agent could not start")}>
        <p className="ticket-meta">
          <Who id={g.agent} /> <span dir="auto">{g.not_started}</span>
        </p>
        <Act op="tickets.give" input={{ ticket: x.id, agent: g.agent }} label={t("Try again")} />
      </Notice>
    );
  return (
    <p className="ticket-meta finger">
      <Who id={g.agent} />
      <span className="muted">{g.elsewhere ? (ready ? t("works elsewhere and was told that it has this. Its program has to take it.") : t("works elsewhere and keeps this until nothing holds it up.")) : g.run ? t("was given this and began:") : ready ? t("was given this and is about to begin.") : t("was given this and begins once nothing holds it up.")}</span>
      {g.run && <Reference subject={`run:${g.run}`} />}
    </p>
  );
}

/** Shown where an agent would do something and none can. */
export const NobodyAble = (p: { about: string }) => (
  <p className="muted">
    {p.about} <Link to="/agents/ready">{t("Add a ready-made one")}</Link>
  </p>
);

/** It was given to an agent that stopped and said so. Nobody has it since, and the agent still works here. */
export function useStopped(d: Detail): string | undefined {
  const { given: g, ticket: x } = d;
  const members = useMembers();
  const several = (useRead("tickets.before_giving", { ticket: x.id }).data?.left ?? []).length > 0;
  const has = !x.hold && (!x.assignee || x.assignee === g?.agent) && x.category === "not_started";
  return g?.ended && !g.silent && !g.not_started && has && !several && members.get(g.agent)?.active ? g.agent : undefined;
}
/** The same agent goes on. Without a word about what is different now, it is likely to stop again. */
export const GiveAgain = (p: { ticket: string; agent: string }) => (
  <FormButton op="tickets.give" label={t("Give it again")} submit={t("Give it again")} primary input={(form) => ({ ticket: p.ticket, agent: p.agent, why: String(form.get("why")).trim() || null })}>
    <TextField name="why" label={t("What is different now")} hint={t("It is read first.")} maxLength={2000} autoFocus rows={3} />
  </FormButton>
);

/** Whoever looked at what an agent handed in says what is missing, and it reads that first. */
export function SendBack(p: { ticket: string; agent: string }) {
  return (
    <FormButton op="tickets.give" label={t("Send back")} submit={t("Send back")} input={(form) => ({ ticket: p.ticket, agent: p.agent, why: String(form.get("why")).trim() || null })}>
      <TextField name="why" label={t("What is wrong or missing")} maxLength={2000} autoFocus rows={2} />
    </FormButton>
  );
}
