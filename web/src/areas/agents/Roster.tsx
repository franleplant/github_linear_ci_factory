// Every agent there is, wherever it runs (FAC-36): what it is doing, who answers for it, what it
// cost, and what came of it. What is not recorded here is said to be unknown.
import { Plus } from "lucide-react";
import { useState } from "react";
import { Link, useSearchParams } from "react-router";
import { useRead } from "../../api/client";
import type { Rostered, RosterNote, RosterState, Subject } from "../../api/ops.gen";
import { fromServer, inOrder, list, number, plural, t } from "../../text";
import { Avatar, Loaded, type Mark, Notice, Reference, Rows, SelectField, StatusMark, Steered, Tag, TextField, Time, type Tone, Who, useKind, useNames, usePrefs, useTeams } from "../../ui";
import { AreaPage } from "./AreaPage";
import { dollars } from "./parts";

/** In the order in which a person wants to see them. */
const states: Record<RosterState, [string, Mark, Tone | undefined]> = {
  working: [t("At work"), "half", "active"],
  waiting: [t("Waiting"), "paused", "wait"],
  silent: [t("Not heard from for hours"), "dashed", "wait"],
  unknown: [t("Nothing on record"), "dashed", undefined],
  idle: [t("Without work"), "empty", undefined],
  paused: [t("Paused"), "paused", undefined],
};
const order = Object.keys(states) as RosterState[];

type Grouping = "state" | "sponsor" | "team" | "none";
/** With more of them, the groups say how many they hold, and open once someone chooses one. */
const FEW = 30;
const groupings: { value: Grouping; name: string }[] = [
  { value: "state", name: t("What they are doing") },
  { value: "sponsor", name: t("Who answers for them") },
  { value: "team", name: t("Team") },
  { value: "none", name: t("Not at all") },
];

/** What a member or team is called in a sentence. */
export function useSubjectName(): (s: Subject | null | undefined) => string {
  const name = useNames();
  const teams = useTeams();
  return (s) => (!s ? t("Nobody") : "member" in s ? name(s.member) : t("The {team} team", { team: teams.get(s.team) ?? s.team }));
}

function NoteTag(p: { note: RosterNote }) {
  const name = useNames();
  if (p.note === "idle") return <Tag tone="wait">{t("Did nothing for two weeks")}</Tag>;
  if (p.note === "costly") return <Tag tone="wait">{t("Costs much for what comes of it")}</Tag>;
  return <Tag tone="wait" long>{t("Does the same as {names}", { names: list(p.note.same.map(name)) })}</Tag>;
}

/** What came of its work, in as few words as possible. */
const results = (a: Rostered): string => resultsOf([a]);
export function resultsOf(all: Rostered[]): string {
  const sum = (of: "merged" | "reverted" | "tickets") => all.reduce((n, a) => n + a.record[of], 0);
  const [merged, reverted, tickets] = [sum("merged"), sum("reverted"), sum("tickets")];
  const said = [
    merged > 0 && plural(merged, { one: "{n} merged", other: "{n} merged" }),
    reverted > 0 && plural(reverted, { one: "{n} taken back", other: "{n} taken back" }),
    tickets > 0 && plural(tickets, { one: "{n} ticket", other: "{n} tickets" }),
  ].filter((x) => x !== false);
  return said.join(", ");
}

/** What one agent is, does now, and did last, on one line. `oneSponsor` where it was said already who answers for all of them. */
export function AgentRow(p: { agent: Rostered; grouping: Grouping; oneSponsor?: boolean }) {
  const a = p.agent;
  const [state, mark, tone] = states[a.state];
  const first = a.work[0];
  // Only what has a page of its own.
  const lately = useKind(a.last?.about ?? "").kind && a.last?.about;
  // A ticket and the pull request that closes it are one piece of work, and have the same title.
  const more = a.work.filter((w) => w.title !== first?.title).length + a.more;
  const s = a.member.sponsor;
  const teams = useTeams();
  const { full } = usePrefs();
  return (
    <li className="row">
      <Avatar member={a.member} />
      <span className="roster-name">
        <Link className="row-main" to={`/agents/a/${a.member.id}`}>
          <span className="name" dir="auto">
            {a.member.name}
          </span>
        </Link>
        {full && a.purpose && (
          <span className="muted small roster-purpose" dir="auto">
            {a.purpose}
          </span>
        )}
        {a.notes.map((n) => (
          <NoteTag key={typeof n === "string" ? n : "same"} note={n} />
        ))}
      </span>
      <span className="roster-doing">
        {p.grouping !== "state" && (
          <StatusMark mark={mark} {...(tone ? { tone } : {})}>
            {state}
          </StatusMark>
        )}
        {!first && lately && (
          <span className="roster-work small">
            <span className="muted">{t("Last:")}</span> <Reference subject={lately} plain whenNear />
          </span>
        )}
        {first && (
          <span className="roster-work" title={fromServer(first.what)}>
            {/* A question or a task is said in words here. Anything else has a name of its own. */}
            {first.about.startsWith("run:") ? <Link to={`/agents/run/${first.about.slice(4)}`}>{first.title}</Link> : <Reference subject={first.about} title={first.title} plain whenNear />}
            {more > 0 && <span className="muted small">{t("and {n} more", { n: number(more) })}</span>}
          </span>
        )}
      </span>
      <span className="roster-sponsor small">{p.oneSponsor ? null : !s ? t("Nobody") : "member" in s ? <Who id={s.member} /> : <bdi>{teams.get(s.team) ?? s.team}</bdi>}</span>
      {(full || p.grouping === "team" || p.grouping === "sponsor") && <span className="roster-results small">{results(a)}</span>}
      {full && <span className="roster-cost small tabular">{a.cost == null ? <span className="muted">{t("Not known")}</span> : dollars(a.cost)}</span>}
      <span className="roster-age small muted">{a.last ? <Time at={a.last.at} style="age" /> : <span title={t("When it last did something is not known")}>{t("never seen")}</span>}</span>
    </li>
  );
}

/** What a group did and cost, beside its name. An agent whose cost is not known is not counted as free. */
function Sums(p: { agents: Rostered[] }) {
  const known = p.agents.filter((a) => a.cost != null);
  const cost = known.reduce((n, a) => n + (a.cost ?? 0), 0);
  const stuck = p.agents.filter((a) => a.state === "waiting" || a.state === "silent").length;
  return (
    <span className="roster-sums small muted">
      <span>{resultsOf(p.agents) || t("Nothing came of it yet")}</span>
      <span>{stuck > 0 && plural(stuck, { one: "{n} waits or is silent", other: "{n} wait or are silent" })}</span>
      <span className="tabular">{known.length === 0 ? t("Cost not known") : known.length < p.agents.length ? t("{amount} or more", { amount: dollars(cost) }) : dollars(cost)}</span>
    </span>
  );
}

type Group = { key: string; name: string; agents: Rostered[] };
function groupsOf(agents: Rostered[], by: Grouping, sponsorName: (s: Subject | null | undefined) => string, teams: Map<string, string>): Group[] {
  if (by === "none") return [{ key: "all", name: t("Agents"), agents }];
  if (by === "state") return order.map((s) => ({ key: s, name: states[s][0], agents: agents.filter((a) => a.state === s) })).filter((g) => g.agents.length > 0);
  const found = new Map<string, Group>();
  for (const a of agents) {
    // An agent in two teams is listed in both.
    const keys = by === "team" ? (a.teams.length > 0 ? a.teams.map((x) => [x, teams.get(x) ?? x]) : [["", t("In no team")]]) : [[JSON.stringify(a.member.sponsor ?? null), sponsorName(a.member.sponsor)]];
    for (const [key = "", name = ""] of keys) {
      const g = found.get(key) ?? { key, name, agents: [] };
      g.agents.push(a);
      found.set(key, g);
    }
  }
  return [...found.values()].sort((a, b) => Number(a.key === "") - Number(b.key === "") || inOrder(a.name, b.name));
}

export function AgentList() {
  const { full } = usePrefs();
  const read = useRead("fleet.roster", {});
  const models = useRead("agents.list", {}).data;
  const sponsorName = useSubjectName();
  const teams = useTeams();
  const [words, setWords] = useState("");
  const [query, setQuery] = useSearchParams();
  const [state, setState] = useState(query.get("state") ?? "");
  const grouping = groupings.find((g) => g.value === query.get("by"))?.value ?? "state";
  const compared = grouping === "team" || grouping === "sponsor";
  const wanted = words.toLowerCase().split(/\s+/).filter(Boolean);
  const fits = (a: Rostered) => {
    const text = [a.member.name, a.purpose, sponsorName(a.member.sponsor), ...a.teams, ...a.work.map((w) => w.title)].join(" ").toLowerCase();
    return (state === "" || (state === "look" ? a.notes.length > 0 : a.state === state)) && wanted.every((w) => text.includes(w));
  };
  return (
    <AreaPage
      at="/agents/all"
      actions={
        <Link to="/agents/new" className="button primary">
          <Plus aria-hidden="true" />
          {t("New agent")}
        </Link>
      }
    >
      <Loaded
        read={read}
        empty={(x) =>
          x.agents.length === 0 && (
            <Notice title={t("There are no agents yet")}>
              <p>{t("An agent has instructions, a model to think with, and only the access you give it. Workflows hand it work.")}</p>
              <Link className="button primary" to="/agents/ready">{t("Choose a ready-made one")}</Link>
            </Notice>
          )
        }
      >
        {(x) => {
          const shown = x.agents.filter(fits).toSorted((a, b) => inOrder(a.member.name, b.member.name));
          const look = x.agents.filter((a) => a.notes.length > 0).length;
          return (
            <>
              {models && !models.can_think && models.items.some((a) => !a.outside) && (
                <Notice title={t("Agents have no model to think with yet")}>
                  <p>{t("You can describe agents already. They start to work once a model is connected.")}</p>
                  <Link to="/agents/models" className="button">
                    {t("Connect a model")}
                  </Link>
                </Notice>
              )}
              <Steered />
              {x.behind.map((b) => (
                <Notice key={JSON.stringify(b.sponsor)} title={t("{name} answers for more agents than they keep up with", { name: sponsorName(b.sponsor) })}>
                  <p>
                    {plural(b.waiting.length, { one: "{n} question or flag has waited for more than a day.", other: "{n} questions and flags have waited for more than a day." })}{" "}
                    {plural(b.agents, { one: "They answer for {n} agent.", other: "They answer for {n} agents." })}
                  </p>
                  <details>
                    <summary>{t("What waits")}</summary>
                    <ul className="roster-waits">
                      {b.waiting.map((w) => (
                        <li key={w}>
                          <Reference subject={w} whenNear />
                        </li>
                      ))}
                    </ul>
                  </details>
                </Notice>
              ))}
              <form className="roster-find" onSubmit={(e) => e.preventDefault()}>
                <TextField type="search" name="words" label={t("Find an agent")} placeholder={t("Name, purpose or work")} onChange={setWords} />
                <SelectField
                  name="state"
                  label={t("Show")}
                  defaultValue={state}
                  onChange={setState}
                  options={[
                    { value: "", name: t("All {n}", { n: number(x.agents.length) }) },
                    ...order.map((s) => ({ value: s, name: `${states[s][0]} (${number(x.agents.filter((a) => a.state === s).length)})` })),
                    { value: "look", name: `${t("Idle, costly, or like another")} (${number(look)})` },
                  ]}
                />
                <SelectField name="grouping" label={t("Group by")} options={groupings} defaultValue={grouping} onChange={(g) => setQuery(g === "state" ? {} : { by: g }, { replace: true })} />
              </form>
              {shown.length === 0 && (
                <p className="muted" role="status">
                  {t("No agent fits. Try fewer or other words.")}
                </p>
              )}
              <div className="roster-groups">
                {groupsOf(shown, grouping, sponsorName, teams).map((g) => {
                  const rows = (
                    <Rows label={g.name} className={full ? "roster" : compared ? "roster made" : "roster few"}>
                      {g.agents.map((a) => (
                        <AgentRow key={a.member.id} agent={a} grouping={grouping} />
                      ))}
                    </Rows>
                  );
                  const title = (
                    <h2>
                      <bdi>{g.name}</bdi> <span className="muted tabular">{number(g.agents.length)}</span>
                    </h2>
                  );
                  return grouping !== "none" ? (
                    <details key={g.key} className="roster-group" open={shown.length <= FEW || (full && !compared)}>
                      <summary>
                        {title}
                        {compared && <Sums agents={g.agents} />}
                      </summary>
                      {rows}
                    </details>
                  ) : (
                    <section key={g.key} className="roster-group">
                      {rows}
                    </section>
                  );
                })}
              </div>
              {(full || compared) && <p className="small muted">{t("Results and cost are of the last 28 days, as far as you can see them. What an agent that works elsewhere costs is not known here.")}</p>}
            </>
          );
        }}
      </Loaded>
    </AreaPage>
  );
}
