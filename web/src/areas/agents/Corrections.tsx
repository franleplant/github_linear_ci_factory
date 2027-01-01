// Corrections that last (FAC-32): saying what an agent should do from now on, choosing where that is
// kept, and seeing which work was given it.
import { Archive } from "lucide-react";
import { type ReactNode, useState } from "react";
import { Link, useNavigate, useParams } from "react-router";
import { useRead } from "../../api/client";
import type { CorrectionChoice as Choice, CorrectionOut, CorrectionState, KeptAt } from "../../api/ops.gen";
import { number, plural, rich, t } from "../../text";
import { Act, By, Dialog, Facts, Form, FormButton, Loaded, Notice, Page, Reference, Row, Rows, Said, Section, Side, StatusMark, Tag, TextField, Time, Who, useMembers } from "../../ui";
import { WhatRestedOnIt } from "./Beliefs";

function StateMark(p: { state: CorrectionState }) {
  switch (p.state) {
    case "proposed":
      return <StatusMark mark="empty" tone="wait">{t("Nobody agreed yet")}</StatusMark>;
    case "waits":
      return <StatusMark mark="half" tone="wait">{t("Agreed, not in force yet")}</StatusMark>;
    case "holds":
      return <StatusMark mark="done" tone="good">{t("Holds")}</StatusMark>;
    case "gone":
      return <StatusMark mark="failed" tone="bad">{t("Taken out where it was kept")}</StatusMark>;
    case "retired":
      return <StatusMark mark="empty">{t("Retired")}</StatusMark>;
  }
}

/** Where it is kept, in a few words. */
function Place(p: { at: KeptAt; team?: string | null | undefined }) {
  const { at } = p;
  if (at === "memory") return t("What the agent remembers");
  if (at === "instructions") return t("The instructions of the agent");
  if (at === "everyone") return t("All agents");
  if (at === "team") return rich("All agents of {team}", { team: <Reference subject={`team:${p.team}`} plain /> });
  if ("guidance" in at)
    return rich("The guidance in {file} of {repository}", { file: <bdi className="mono">{at.guidance.path}</bdi>, repository: <Reference subject={`repo:${at.guidance.repo}`} plain /> });
  return <Link to={`/agents/rule/${encodeURIComponent(at.rule.proposal)}`}>{t("A rule")}</Link>;
}

/** Says what should hold from now on, because of this work of an agent. */
export function Correct(p: { about: string; /** What they wrote already. */ text?: string | undefined; onClose: () => void }) {
  const go = useNavigate();
  return (
    <Form op="corrections.propose" submit={t("Choose where to keep it")} input={(form) => ({ about: p.about, text: String(form.get("text")) })} onCancel={p.onClose} onDone={(c) => void go(`/agents/correction/${c.id}`)}>
      <TextField name="text" label={t("What should the agent do from now on?")} hint={t("Write it as you would tell the agent. It reads exactly this before every task.")} rows={3} maxLength={1000} required autoFocus defaultValue={p.text ?? ""} />
    </Form>
  );
}
export function CorrectForGood(p: { about: string; text?: string | undefined; label?: string }) {
  const [open, setOpen] = useState(false);
  const close = () => setOpen(false);
  return (
    <>
      <button type="button" className="button" aria-haspopup="dialog" onClick={() => setOpen(true)}>
        {p.label ?? t("Correct for good")}
      </button>
      <Dialog open={open} label={t("Correct for good")} onClose={close}>
        <Correct about={p.about} text={p.text} onClose={close} />
      </Dialog>
    </>
  );
}

/**
 * Where a reviewer just asked for changes: that they asked other agents for much the same, with the way to
 * say it once for all of them, or that a correction says it already. Nothing the first time.
 */
export function AskedBefore(p: { about: string; /** The whole review, if it is on the screen. */ review?: string; /** What to show the first time. */ first?: ReactNode }) {
  const x = useRead("corrections.asked_before", { about: p.about }).data;
  if (!x) return null;
  const { said, before, text } = x;
  if (said)
    return (
      <div className="agent-asked">
        <p>
          {said.state === "holds"
            ? said.unheard
              ? t("A correction says this already. The agent hears it with the next thing it does here.")
              : said.told
                ? rich("The agent was told this already ({when}).", { when: <Time key="when" at={said.told} /> })
                : t("A correction says this already.")
            : t("You wrote this down for good, but it does not hold yet.")}{" "}
          <Link to={`/agents/correction/${said.correction}`}>{said.state === "proposed" ? t("Choose where to keep it") : t("See whether it helps")}</Link>
        </p>
      </div>
    );
  if (before.length === 0 || !text) return p.first ?? null;
  const agents = new Set(before.map((b) => b.agent)).size;
  const shown = before.slice(0, 3);
  return (
    <div className="agent-asked">
      <p>
        {plural(agents, { one: "You asked {n} agent for much the same before:", other: "You asked {n} agents for much the same before:" })}{" "}
        {/* Under a short review it is clear which sentence that is. */}
        {(!p.review || p.review.length > 120) && <q dir="auto">{text}</q>}
      </p>
      <ul className="plain">
        {shown.map((b) => (
          <li key={b.about} className="finger">
            <Reference subject={b.about} plain /> <Who id={b.agent} />
          </li>
        ))}
        {before.length > shown.length && <li className="muted small">{t("and {n} more", { n: number(before.length - shown.length) })}</li>}
      </ul>
      <CorrectForGood about={p.about} text={text} label={t("Say it once for all of them")} />
    </div>
  );
}

function CorrectionRow(p: { of: CorrectionOut; who?: boolean }) {
  const x = p.of;
  return (
    <Row
      to={`/agents/correction/${x.id}`}
      title={x.text}
      meta={
        <>
          {p.who && !x.reach && <Who id={x.agent} />} {x.kept && <Place at={x.kept.at} team={x.kept.team} />}{x.reach && " · "}
          {x.reach && t("{n} of {all} were told", { n: number(x.reach.told.length), all: number(x.reach.told.length + x.reach.waiting.length) })}{" "}
          {!x.reach && x.given > 0 && plural(x.given, { one: "given to {n} run", other: "given to {n} runs" })}{" "}
          {x.against.length > 0 && <Tag tone="wait">{t("Another says the opposite")}</Tag>}
        </>
      }
      status={<StateMark state={x.state} />}
    />
  );
}

/** Everything that people said should hold from now on, whichever agent it began with. */
export function AllCorrections() {
  const x = useRead("corrections.list", {}).data;
  if (!x?.items.length) return null;
  return (
    <Section title={t("What people corrected for good")}>
      <Rows label={t("What people corrected for good")}>
        {x.items.map((c) => (
          <CorrectionRow key={c.id} of={c} who />
        ))}
      </Rows>
      {x.cut && <p className="muted">{t("These are the latest. Those before are on the page of each agent.")}</p>}
    </Section>
  );
}
/** What people corrected about one agent. */
export function CorrectionsOf(p: { agent: string; active: boolean }) {
  const read = useRead("corrections.list", { agent: p.agent });
  const n = read.data?.items.length ?? 0;
  if (!p.active && n === 0) return null;
  return (
    <Section title={t("Corrections")} folded note={n > 0 && number(n)} actions={p.active && <CorrectForGood about={`agent:${p.agent}`} />}>
      <Loaded read={read}>
        {(x) =>
          x.items.length === 0 ? (
            <p className="muted">{t("Nobody has corrected it for good. You can do that here, or beside the work that was wrong.")}</p>
          ) : (
            <Rows label={t("Corrections")}>
              {x.items.map((c) => (
                <CorrectionRow key={c.id} of={c} />
              ))}
            </Rows>
          )
        }
      </Loaded>
    </Section>
  );
}
/** Beside the work that was corrected. Nothing for work of a person. */
export function CorrectionsAbout(p: { about: string; agent: string }) {
  const isAgent = useMembers().get(p.agent)?.kind === "agent";
  const all = useRead("corrections.list", { about: p.about }, isAgent).data?.items ?? [];
  if (!isAgent) return null;
  return (
    <Side title={t("Corrections")}>
      {all.length > 0 && (
        <Rows label={t("Corrections")}>
          {all.map((c) => (
            <CorrectionRow key={c.id} of={c} />
          ))}
        </Rows>
      )}
      <CorrectForGood about={p.about} />
    </Side>
  );
}
/** What a run was given, and once it is over, a way to say what should hold from now on. */
export function CorrectionsOfRun(p: { run: string; over: boolean }) {
  return (
    <>
      <CorrectionsGiven run={p.run} />
      {p.over && (
        <div className="actions">
          <CorrectForGood about={`run:${p.run}`} />
        </div>
      )}
    </>
  );
}
/** The corrections that a run began with. */
function CorrectionsGiven(p: { run: string }) {
  const all = useRead("corrections.list", { run: p.run }).data?.items ?? [];
  if (all.length === 0) return null;
  return (
    <details>
      <summary>{plural(all.length, { one: "Was given {n} correction", other: "Was given {n} corrections" })}</summary>
      <ul>
        {all.map((c) => (
          <li key={c.id}>
            <Link to={`/agents/correction/${c.id}`} dir="auto">{c.text}</Link>
          </li>
        ))}
      </ul>
    </details>
  );
}

const key = (c: Choice) => JSON.stringify([c.at, c.team]);

/** By name, as everywhere. */
function Names(p: { agents: string[] }) {
  const names = [...useMembers().values()].filter((m) => p.agents.includes(m.id));
  return (
    <span className="agent-names">
      {names.map((a) => (
        <Who key={a.id} id={a.id} />
      ))}
    </span>
  );
}

/** Whom it reaches. All of them by name if they are few, because one of them may be a surprise. */
function Reached(p: { agents: string[]; merges: boolean }) {
  const list = <Names agents={p.agents} />;
  if (!p.merges)
    return (
      <>
        <p>{plural(p.agents.length, { one: "{n} agent hears of it with the next thing it does here, also if it is at work already.", other: "{n} agents hear of it with the next thing they do here, also those at work already." })}</p>
        <details>
          <summary>{t("Which agents")}</summary>
          {list}
        </details>
      </>
    );
  if (p.agents.length <= 6)
    return (
      <p>
        {t("This opens a pull request. It reaches these agents once that merges:")} {list}
      </p>
    );
  return (
    <>
      <p>{t("This opens a pull request. It reaches {n} agents once that merges.", { n: number(p.agents.length) })}</p>
      <details>
        <summary>{t("Which agents")}</summary>
        {list}
      </details>
    </>
  );
}

/** `asked`: the agents who were asked for the same, all of whom it should reach. */
function Choose(p: { of: CorrectionOut; asked: string[] }) {
  const { choices, text, id } = p.of;
  const first = choices.find((c) => c.may && p.asked.every((a) => c.reaches.includes(a))) ?? choices.find((c) => c.may);
  const [at, setAt] = useState(first && key(first));
  const chosen = choices.find((c) => key(c) === at);
  const reach = (c: Choice) => plural(c.reaches.length, { one: "reaches {n} agent", other: "reaches {n} agents" });
  return (
    <Section title={t("Where should it be kept?")}>
      <fieldset className="correction-places">
        <legend className="unseen">{t("Where should it be kept?")}</legend>
        {choices.map((c) => (
          <label key={key(c)} className="check-line">
            <input type="radio" name="at" value={key(c)} checked={at === key(c)} disabled={!c.may} onChange={() => setAt(key(c))} />
            <span>
              <Place at={c.at} team={c.team} />
            </span>
            <span className="small muted">
              {c.at === "memory" || c.at === "instructions" ? t("only this agent") : reach(c)}
              {!c.may && <> · {t("you cannot change this")}</>}
            </span>
          </label>
        ))}
      </fieldset>
      {chosen && (
        <>
          {p.asked.length > 1 && (
            <p>
              {p.asked.every((a) => chosen.reaches.includes(a))
                ? plural(p.asked.length, { one: "It reaches the {n} agent that you asked.", other: "It reaches all {n} agents that you asked." })
                : t("It reaches only {n} of the {all} agents that you asked.", { n: number(p.asked.filter((a) => chosen.reaches.includes(a)).length), all: number(p.asked.length) })}
            </p>
          )}
          {chosen.at !== "memory" && chosen.at !== "instructions" && <Reached agents={chosen.reaches} merges={typeof chosen.at === "object" && "guidance" in chosen.at} />}
          <Act op="corrections.keep" input={{ correction: id, at: chosen.at, team: chosen.team ?? null, text }} label={t("Keep exactly this")} primary />
        </>
      )}
      {!first && <p>{t("Someone who answers for the agent, manages one of its teams, or can change the repository has to agree. They see it on the page of the agent and under Rules.")}</p>}
    </Section>
  );
}

const since = (n: number, told: boolean) => {
  if (told) return n === 0 ? t("Not once since they were told.") : plural(n, { one: "{n} time since they were told.", other: "{n} times since they were told." });
  return n === 0 ? t("Not once since.") : plural(n, { one: "{n} time since.", other: "{n} times since." });
};
/** Who heard it, and whether the same went on. */
function Outcome(p: { of: CorrectionOut }) {
  const { of } = p;
  const { reach, helped, again_since: again, state } = p.of;
  if (state !== "holds" || !(reach || helped || again > 0)) return null;
  const all = reach ? reach.told.length + reach.waiting.length : 0;
  // Of a pull request it counts what people asked for, and only of agents that had heard it.
  const asks = /^(pull|ticket):/.test(of.about);
  return (
    <Section title={t("Did it help?")}>
      {reach && (
        <p>
          {reach.waiting.length === 0 ? plural(all, { one: "The agent it is for was told.", other: "All {n} agents were told." }) : t("{n} of {all} agents were told. The others hear of it with the next thing they do here.", { n: number(reach.told.length), all: number(all) })}
        </p>
      )}
      {helped && (
        <p>
          {asks
            ? plural(helped.before, { one: "People asked for it {n} time in the week before.", other: "People asked for it {n} times in the week before." })
            : plural(helped.before, { one: "It happened {n} time in the week before.", other: "It happened {n} times in the week before." })}{" "}
          {/* What nobody heard cannot have helped. */}
          {(helped.since > 0 || reach?.told.length !== 0) && <strong>{since(helped.since, reach != null && asks)}</strong>}
        </p>
      )}
      {again > 0 && <p>{plural(again, { one: "People had to say much the same {n} more time.", other: "People had to say much the same {n} more times." })}</p>}
      {((helped && helped.since > 0) || again > 0) && (
        <p className="muted">
          {t("Something that is checked holds better than something that is read.")} <Link to="/agents/rules">{t("Rules")}</Link> · <Link to="/workflows">{t("Workflows")}</Link>
        </p>
      )}
      {reach && reach.waiting.length > 0 && (
        <details>
          <summary>{t("Not told yet")}</summary>
          <Names agents={reach.waiting} />
        </details>
      )}
    </Section>
  );
}

/** Work from before the agents heard it. Which of it is wrong, only a person can tell, so nothing is chosen yet. */
function MayHaveIt(p: { of: CorrectionOut }) {
  const { id } = p.of;
  const found = useRead("corrections.earlier", { correction: id }, p.of.state === "holds").data;
  const rests = useRead("corrections.same_belief", { correction: id }, p.of.guess != null).data;
  const [picked, setPicked] = useState<string[]>([]);
  if (!found || (p.of.guess != null && !rests)) return null;
  // What rests on the guess is shown above, with what came of it.
  const above = new Set((rests?.items ?? []).flatMap((i) => [i.about, i.ticket]));
  const x = { ...found, items: found.items.filter((i) => !above.has(i.about)) };
  const again = (x.again ?? []).filter((a) => !above.has(a.ticket));
  const done = again.length > 0 && (
    <Section title={t("Done again")} folded note={t("{done} of {all}", { done: number(again.filter((a) => a.done).length), all: number(again.length) })}>
      <ul className="plain">
        {again.map((a) => (
          <li key={a.ticket} className="finger">
            <Reference subject={a.ticket} />
          </li>
        ))}
      </ul>
    </Section>
  );
  if (x.items.length === 0) return done || null;
  const work = picked.filter((a) => x.items.some((i) => i.about === a));
  return (
    <>
      <Section title={t("Finished before, and may be wrong")}>
        <p className="muted">
          {x.cut
            ? t("These name what this is about. There is more than was looked through.")
            : plural(x.looked_at, { one: "Agents finished {n} thing before they heard this, and it names what this is about.", other: "Agents finished {n} things before they heard this. These name what it is about." })}
        </p>
        <fieldset className="correction-earlier">
          <legend className="unseen">{t("Which are wrong?")}</legend>
          {x.items.map((i) => (
            <div key={i.about} className="correction-was">
              <input type="checkbox" id={`was-${i.about}`} disabled={i.cannot === true} checked={work.includes(i.about)} onChange={(e) => setPicked(e.target.checked ? [...work, i.about] : work.filter((a) => a !== i.about))} />
              <label htmlFor={`was-${i.about}`} dir="auto">
                {i.title}
              </label>
              {i.line ? (
                <code className="small" dir="ltr" title={t("{path}, line {line}", { path: i.line.path, line: number(i.line.line) })}>
                  {i.line.text}
                </code>
              ) : (
                <span className="muted small" dir="auto">
                  {i.said}
                </span>
              )}
              <Link to={`/at/${i.about}`} className="small" aria-label={t("Open {title}", { title: i.title })}>
                {t("Open")}
              </Link>
            </div>
          ))}
        </fieldset>
        {work.length > 0 && <Act op="corrections.redo" input={{ correction: id, work }} label={plural(work.length, { one: "Have {n} done again", other: "Have {n} done again" })} primary />}
      </Section>
      {done}
    </>
  );
}

export function OneCorrection() {
  const { id = "" } = useParams();
  const read = useRead("corrections.get", { correction: id });
  const about = read.data?.about ?? "";
  const open = read.data?.state === "proposed";
  const asked = useRead("corrections.asked_before", { about }, open);
  const who = read.data ? [...new Set([read.data.agent, ...(asked.data?.before ?? []).map((b) => b.agent)])] : [];
  return (
    <Loaded read={read}>
      {(x) => (
        <Page
          title={t("Correction")}
          crumbs={[{ name: t("Agents"), to: "/agents" }, { name: t("Rules"), to: "/agents/rules" }]}
          actions={
            x.state !== "retired" && (
              <>
                {!(x.kept && typeof x.kept.at === "object" && "rule" in x.kept.at) && (
                  <FormButton op="corrections.change" editing={`correction:${x.id}`} label={t("Change")} submit={t("Save")} input={(form) => ({ correction: x.id, text: String(form.get("text")) })}>
                    <TextField name="text" label={t("What should the agent do from now on?")} rows={3} maxLength={1000} required autoFocus defaultValue={x.text} />
                  </FormButton>
                )}
                <FormButton op="corrections.retire" icon={<Archive aria-hidden="true" />} label={x.kept ? t("Retire") : t("Decline")} input={(form) => ({ correction: x.id, why: String(form.get("why")) })}>
                  <TextField name="why" label={t("Why")} rows={2} required autoFocus />
                </FormButton>
              </>
            )
          }
        >
          <p className="agent-state">
            <StateMark state={x.state} /> {x.kept && <span><Place at={x.kept.at} team={x.kept.team} /></span>} {x.kept?.through && <Reference subject={x.kept.through} />}
          </p>
          {x.state === "waits" && x.kept?.through && <p>{t("Whoever begins before that pull request merges does not hear this.")}</p>}
          {x.guess && (
            <p className="muted">
              <s dir="auto">{x.guess}</s>
            </p>
          )}
          <blockquote>
            <Said text={x.text} />
          </blockquote>
          {x.untrusted && (
            <Notice title={t("From someone who cannot change this")}>{t("It is only a proposal. Read it as you would read anything from outside before you agree.")}</Notice>
          )}
          {x.before && (
            <Notice title={x.before.given ? t("The earlier correction did not work") : t("Someone said much the same before")}>
              <p>
                {x.before.given
                  ? t("This work was given it, and the same had to be said again. Something that is checked holds better than something that is read: make it a rule, or a check in a workflow.")
                  : t("It holds, but it is not known that this work was given it.")}
              </p>
              <p>
                <Reference subject={`correction:${x.before.correction}`} /> · <Link to="/agents/rules">{t("Rules")}</Link> · <Link to="/workflows">{t("Workflows")}</Link>
              </p>
            </Notice>
          )}
          {x.against.length > 0 && (
            <Notice title={t("Another correction seems to say the opposite")}>
              <p>{t("An agent that gets both would read both. Change or retire one of them.")}</p>
              {x.against.map((c) => (
                <p key={c}>
                  <Reference subject={`correction:${c}`} />
                </p>
              ))}
            </Notice>
          )}
          {x.state === "proposed" && !asked.isLoading && <Choose key={x.text} of={x} asked={who} />}
          {x.guess && <WhatRestedOnIt of={x} />}
          <MayHaveIt of={x} />
          <Outcome of={x} />
          <Facts
            facts={[
              [t("Agent"), <Who key="agent" id={x.agent} />],
              [t("Corrected"), <Reference key="about" subject={x.about} />],
              [t("Said by"), <span key="by"><By of={x.by} /> <Time at={x.at} /></span>],
              ...(x.kept ? [[t("Agreed by"), <span key="kept"><By of={x.kept.by} /> <Time at={x.kept.when} /></span>] as [string, React.ReactNode]] : []),
              ...(x.ended ? [[t("Ended by"), <span key="ended"><By of={x.ended.by} /> <Time at={x.ended.at} /> <bdi>{x.ended.why}</bdi></span>] as [string, React.ReactNode]] : []),
            ]}
          />
          {x.kept && (x.state === "waits" ? x.given > 0 : !x.reach || x.given > 0) && (
            <Section title={t("Work that was given it")}>
              {x.given === 0 ? (
                <p className="muted">{t("None yet.")}</p>
              ) : (
                <>
                  <p className="muted">{plural(x.given, { one: "{n} run began with it.", other: "{n} runs began with it." })}</p>
                  <ul className="plain">
                    {x.runs.map((r) => (
                      <li key={r}>
                        <Reference subject={`run:${r}`} />
                      </li>
                    ))}
                  </ul>
                </>
              )}
            </Section>
          )}
        </Page>
      )}
    </Loaded>
  );
}
