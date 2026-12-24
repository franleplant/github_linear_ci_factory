// Corrections that last (FAC-32): saying what an agent should do from now on, choosing where that is
// kept, and seeing which work was given it.
import { Archive } from "lucide-react";
import { useState } from "react";
import { Link, useNavigate, useParams } from "react-router";
import { useRead } from "../../api/client";
import type { CorrectionChoice as Choice, CorrectionOut, CorrectionState, KeptAt } from "../../api/ops.gen";
import { number, plural, rich, t } from "../../text";
import { Act, By, Dialog, Facts, Form, FormButton, Loaded, Notice, Page, Reference, Row, Rows, Said, Section, Side, StatusMark, Tag, TextField, Time, Who, useMembers } from "../../ui";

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
function Place(p: { at: KeptAt }) {
  const { at } = p;
  if (at === "memory") return t("What the agent remembers");
  if (at === "instructions") return t("The instructions of the agent");
  if ("guidance" in at)
    return rich("The guidance in {file} of {repository}", { file: <bdi className="mono">{at.guidance.path}</bdi>, repository: <Reference subject={`repo:${at.guidance.repo}`} plain /> });
  return <Link to={`/agents/rule/${encodeURIComponent(at.rule.proposal)}`}>{t("A rule")}</Link>;
}

/** Says what should hold from now on, because of this work of an agent. */
export function Correct(p: { about: string; onClose: () => void }) {
  const go = useNavigate();
  return (
    <Form op="corrections.propose" submit={t("Choose where to keep it")} input={(form) => ({ about: p.about, text: String(form.get("text")) })} onCancel={p.onClose} onDone={(c) => void go(`/agents/correction/${c.id}`)}>
      <TextField name="text" label={t("What should the agent do from now on?")} hint={t("Write it as you would tell the agent. It reads exactly this before every task.")} rows={3} maxLength={1000} required autoFocus />
    </Form>
  );
}
export function CorrectForGood(p: { about: string }) {
  const [open, setOpen] = useState(false);
  const close = () => setOpen(false);
  return (
    <>
      <button type="button" className="button" aria-haspopup="dialog" onClick={() => setOpen(true)}>
        {t("Correct for good")}
      </button>
      <Dialog open={open} label={t("Correct for good")} onClose={close}>
        <Correct about={p.about} onClose={close} />
      </Dialog>
    </>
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
          {p.who && <Who id={x.agent} />} {x.kept && <Place at={x.kept.at} />} {x.given > 0 && plural(x.given, { one: "given to {n} run", other: "given to {n} runs" })}{" "}
          {x.against.length > 0 && <Tag tone="wait">{t("Another says the opposite")}</Tag>}
        </>
      }
      status={<StateMark state={x.state} />}
    />
  );
}

/** What people corrected about one agent. */
export function CorrectionsOf(p: { agent: string; ifAny?: boolean }) {
  const read = useRead("corrections.list", { agent: p.agent });
  if (p.ifAny && !read.data?.items.length) return null;
  return (
    <Section title={t("Corrections")} folded>
      <Loaded read={read}>
        {(x) =>
          x.items.length === 0 ? (
            <p className="muted">{t("Nobody has corrected this agent for good. You can, on a pull request, a run or a message of it.")}</p>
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

const key = (at: KeptAt) => JSON.stringify(at);

/** Whom it reaches. All of them by name if they are few, because one of them may be a surprise. */
function Reached(p: { agents: string[] }) {
  // By name, as everywhere.
  const names = [...useMembers().values()].filter((m) => p.agents.includes(m.id));
  const list = (
    <span className="agent-names">
      {names.map((a) => (
        <Who key={a.id} id={a.id} />
      ))}
    </span>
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

function Choose(p: { of: CorrectionOut }) {
  const { choices, text, id } = p.of;
  const first = choices.find((c) => c.may);
  const [at, setAt] = useState(first && key(first.at));
  const chosen = choices.find((c) => key(c.at) === at);
  const reach = (c: Choice) => plural(c.reaches.length, { one: "reaches {n} agent", other: "reaches {n} agents" });
  return (
    <Section title={t("Where should it be kept?")}>
      <fieldset className="correction-places">
        <legend className="unseen">{t("Where should it be kept?")}</legend>
        {choices.map((c) => (
          <label key={key(c.at)} className="check-line">
            <input type="radio" name="at" value={key(c.at)} checked={at === key(c.at)} disabled={!c.may} onChange={() => setAt(key(c.at))} />
            <span>
              <Place at={c.at} />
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
          {typeof chosen.at === "object" && "guidance" in chosen.at && (
            <Reached agents={chosen.reaches} />
          )}
          <Act op="corrections.keep" input={{ correction: id, at: chosen.at, text }} label={t("Keep exactly this")} primary />
        </>
      )}
      {!first && <p>{t("Someone who answers for the agent, or can change the repository, has to agree. They see it on the page of the agent.")}</p>}
    </Section>
  );
}

export function OneCorrection() {
  const { id = "" } = useParams();
  const read = useRead("corrections.get", { correction: id });
  return (
    <Loaded read={read}>
      {(x) => (
        <Page
          title={t("Correction")}
          crumbs={[{ name: t("Agents"), to: "/agents/all" }]}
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
            <StateMark state={x.state} /> {x.kept && <Place at={x.kept.at} />} {x.kept?.through && <Reference subject={x.kept.through} />}
          </p>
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
              <p>{t("The agent would read both. Change or retire one of them.")}</p>
              {x.against.map((c) => (
                <p key={c}>
                  <Reference subject={`correction:${c}`} />
                </p>
              ))}
            </Notice>
          )}
          {x.state === "proposed" && <Choose key={x.text} of={x} />}
          <Facts
            facts={[
              [t("Agent"), <Who key="agent" id={x.agent} />],
              [t("Corrected"), <Reference key="about" subject={x.about} />],
              [t("Said by"), <span key="by"><By of={x.by} /> <Time at={x.at} /></span>],
              ...(x.kept ? [[t("Agreed by"), <span key="kept"><By of={x.kept.by} /> <Time at={x.kept.when} /></span>] as [string, React.ReactNode]] : []),
              ...(x.ended ? [[t("Ended by"), <span key="ended"><By of={x.ended.by} /> <Time at={x.ended.at} /> <bdi>{x.ended.why}</bdi></span>] as [string, React.ReactNode]] : []),
            ]}
          />
          {x.kept && (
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
