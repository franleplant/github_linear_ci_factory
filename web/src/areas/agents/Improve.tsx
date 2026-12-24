// A change to an agent or a workflow that a model proposes from what went wrong in its work (FAC-24). It is tried on past
// tasks beside the version in force, and a person decides on the page of that comparison.
import { Sparkles } from "lucide-react";
import { Link, useNavigate, useParams } from "react-router";
import { useRead } from "../../api/client";
import { fromServer, plural, t } from "../../text";
import { FormButton, Loaded, Notice, Page, Reference, Said, Section, TextField } from "../../ui";
import { dollars } from "./parts";

/** Under this many tasks no winner is named. The rule itself is on the server. */
const FEWEST = 10;

export function HowMany() {
  return (
    <>
      <TextField name="most" label={t("How many of the latest ones")} hint={t("From 1 to 100. It takes at least {n} to say that one is better.", { n: FEWEST })} type="number" defaultValue="20" required />
      <TextField name="dollars" label={t("At most for one, in dollars")} hint={t("Each version does each of them once, and the models cost what they always do.")} type="number" />
    </>
  );
}
/** What was filled in there. */
export const counts = (form: FormData) => ({
  most: Number(form.get("most")),
  ...(form.get("dollars") ? { dollars: Number(form.get("dollars")) } : {}),
});

export function Improve(p: { agent: string } | { workflow: string }) {
  const go = useNavigate();
  if ("workflow" in p)
    return (
      <p>
        <FormButton op="agents.improve_workflow" label={t("Propose an improvement")} submit={t("Propose")} input={() => ({ workflow: p.workflow })} onDone={(d) => void go(`/agents/improve/${d.id}`)}>
          <p>{t("A model reads the latest runs that failed, were done only in part, or whose changes were sent back. It proposes a change to the workflow. Nothing changes until you put it in force.")}</p>
        </FormButton>
      </p>
    );
  return (
    <FormButton op="agents.improve" submit={t("Propose")} input={() => ({ agent: p.agent })} onDone={(d) => void go(`/agents/improve/${d.id}`)}>
      <p>{t("A model reads the latest tasks that failed, were done only in part, or whose changes were sent back. It proposes a change to the agent. Nothing changes until you put it in force.")}</p>
    </FormButton>
  );
}

/** The lines that go and those that come. What stays the same is left out. */
export function Changed(p: { agent: string; workflow?: string | null | undefined; version: number; text: string }) {
  const agent = useRead("agents.get", { agent: p.agent, version: p.version }, !p.workflow).data?.text;
  const workflow = useRead("workflows.get", { workflow: p.workflow ?? "", version: p.version }, !!p.workflow).data?.version.text;
  const before = p.workflow ? workflow : agent;
  if (before == null) return null;
  const [old, now] = [before.trimEnd().split("\n"), p.text.trimEnd().split("\n")];
  const go = old.filter((l) => l.trim() && !now.includes(l));
  const come = now.filter((l) => l.trim() && !old.includes(l));
  if (go.length + come.length === 0) return <p className="muted">{t("The text is the same as before.")}</p>;
  return (
    <pre className="source agent-changed" dir="ltr">
      {go.map((l, i) => (
        <del key={`-${i}`}>
          <span className="unseen">{t("Goes:")} </span>
          {l}
        </del>
      ))}
      {come.map((l, i) => (
        <ins key={`+${i}`}>
          <span className="unseen">{t("Comes:")} </span>
          {l}
        </ins>
      ))}
    </pre>
  );
}

/** The way back to the agent or the workflow that something is about. */
export function useOf(of: { agent: string; workflow?: string | null | undefined } | null | undefined) {
  const agent = useRead("agents.get", { agent: of?.agent ?? "" }, !!of && !of.workflow).data;
  const workflow = useRead("workflows.get", { workflow: of?.workflow ?? "" }, !!of?.workflow).data;
  if (!of) return [{ name: t("Agents"), to: "/agents/all" }];
  if (of.workflow)
    return [
      { name: t("Workflows"), to: "/workflows/all" },
      { name: workflow?.workflow.name ?? of.workflow, to: `/agents/workflow/${of.workflow}` },
    ];
  return [
    { name: t("Agents"), to: "/agents/all" },
    { name: agent?.member.name ?? of.agent, to: `/agents/a/${of.agent}` },
  ];
}

/** A task by what the agent was told, because its runs all have the agent's name. */
function Learned(p: { run: string }) {
  const first = useRead("agents.transcript", { run: p.run, at: 0 }).data?.items[0]?.part;
  const task = first && "began" in first ? first.began.task.split("\n").find((l) => l.trim()) : undefined;
  if (!task) return <Reference subject={`run:${p.run}`} />;
  return (
    <Link to={`/agents/run/${p.run}`} dir="auto">
      {task}
    </Link>
  );
}

/** Both versions do past work again, so that a person decides on more than the text. */
function TryIt(p: { draft: string; of: { agent: string; workflow?: string | null | undefined; version: number } }) {
  const go = useNavigate();
  const { of } = p;
  if (of.workflow)
    return (
      <FormButton
        op="agents.compare_workflow"
        label={t("Try it on past runs")}
        submit={t("Try it")}
        primary
        input={(form) => ({ workflow: of.workflow ?? "", first: of.version, draft: p.draft, ...counts(form) })}
        onDone={(c) => void go(`/agents/compare/${c.id}`)}
      >
        <p>{t("The version in force and the proposed one do the same past runs again. Agents only rehearse and commands run without secrets, so nothing they do is kept. After that you can put the proposal in force.")}</p>
        <HowMany />
      </FormButton>
    );
  return (
    <FormButton
      op="agents.compare"
      label={t("Try it on past tasks")}
      submit={t("Try it")}
      primary
      input={(form) => ({ agent: of.agent, first: of.version, draft: p.draft, ...counts(form) })}
      onDone={(c) => void go(`/agents/compare/${c.id}`)}
    >
      <p>{t("The version in force and the proposed one do the same past tasks again. They only rehearse, so nothing they do is kept. After that you can put the proposal in force.")}</p>
      <HowMany />
    </FormButton>
  );
}

export function Improvement() {
  const { draft = "" } = useParams();
  const read = useRead("agents.get_draft", { draft });
  const of = read.data?.improves;
  const crumbs = useOf(of);
  return (
    <Loaded read={read}>
      {(d) => (
        <Page title={t("Proposed improvement")} crumbs={crumbs} actions={d.state === "ready" && of && <TryIt draft={d.id} of={of} />}>
          {d.state === "writing" && (
            <p role="status">
              <Sparkles aria-hidden="true" /> {t("{model} is reading what went wrong and writes a proposal.", { model: d.model })}
            </p>
          )}
          {d.state === "failed" && <Notice title={t("There is no proposal")}>{fromServer(d.said)}</Notice>}
          {d.state === "unclear" && <Said text={d.said} />}
          {d.state === "ready" && of && (
            <>
              <Said text={d.said} />
              <Changed agent={of.agent} workflow={of.workflow} version={of.version} text={d.text} />
            </>
          )}
          {of && (
            <Section title={plural(of.runs.length, { one: "Learned from {n} task that went wrong", other: "Learned from {n} tasks that went wrong" })}>
              <ul className="learned-from">
                {of.runs.map((r, i) => (
                  <li key={r}>
                    {of.workflow ? <Link to={`/workflows/run/${r}`}>{t("Run {n}", { n: i + 1 })}</Link> : <Learned run={r} />}
                  </li>
                ))}
              </ul>
            </Section>
          )}
          {d.cost > 0 && <p className="small muted">{t("Written by {model} for {cost}", { model: d.model, cost: dollars(d.cost) })}</p>}
        </Page>
      )}
    </Loaded>
  );
}
