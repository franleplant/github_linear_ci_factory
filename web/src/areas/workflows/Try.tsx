// Testing a workflow without effects (WF-7, WF-8): choosing what to test it with and what each step
// does, and showing what it would have done.
import { FlaskConical } from "lucide-react";
import { Fragment, type ReactNode, useId, useState } from "react";
import { Link, useLocation, useNavigate, useSearchParams } from "react-router";
import { call, useAct, useRead } from "../../api/client";
import { type OpName, type Ops, type Run, type StepRun, type TrialStep, type TryEvent, type WorkflowTrigger, events, ops } from "../../api/ops.gen";
import { duration, fromServer, relative, rich, t } from "../../text";
import { Facts, Loaded, More, Notice, Reference, RefusalText, Section, SelectField, StatusMark, TextField, ThingsField, Time, Who, runStates } from "../../ui";
import { dollars } from "./common";
import { readMoment } from "../agents/conditions";
import { sayEvent, sayTrigger } from "../agents/moments";
import { saySchedule } from "./schedule";
import { InputField, inputsOf } from "./inputs";
import { RunRows } from "./rows";

type Detail = Ops["workflows.get"]["output"];
type Definition = Detail["version"]["definition"];
type Step = NonNullable<Definition["steps"]>[number];

/** What a trigger waits for, in words. */
function triggerName(x: WorkflowTrigger): string {
  if (x.event) return sayTrigger(x);
  if (x.by_hand) return t("Started by hand");
  if (x.schedule) return saySchedule(x.schedule, x.zone);
  if (x.request) return t("The web request {name}", { name: x.request });
  return t("Started by another workflow");
}

const kinds: Record<StepRun["kind"], string> = {
  command: t("Command"),
  deploy: t("Deployment"),
  preview: t("Preview"),
  workbench: t("Workbench"),
  agent: t("Agent"),
  ask: t("Question"),
  act: t("Action"),
  call: t("Web request"),
  wait: t("Wait"),
  workflow: t("Workflow"),
};
const kindOf = (s: Step): StepRun["kind"] =>
  s.deploy ? "deploy" : s.preview ? "preview" : s.workbench ? "workbench" : s.run ? "command" : s.agent ? "agent" : s.ask ? "ask" : s.act ? "act" : s.call ? "call" : s.workflow ? "workflow" : "wait";

type Source = "past" | "ticket" | "hand" | "sample";
const sources: Record<Source, string> = { past: t("Something that happened"), ticket: t("A ticket you choose"), hand: t("Started by hand"), sample: t("A made-up event") };

/** The events that it listens for, as they happened. */
function PastEvents(p: { workflow: string; text: string | undefined }) {
  const read = useRead("workflows.past", { workflow: p.workflow, ...(p.text === undefined ? {} : { text: p.text }) });
  const id = useId();
  return (
    <Loaded
      read={read}
      empty={(r) =>
        r.items.length === 0 && (
          <Notice title={t("Nothing to test it with yet")}>
            <p>{t("Nothing that this workflow listens for happened lately. Test it with a made-up event instead.")}</p>
          </Notice>
        )
      }
    >
      {(r) => (
        <ul className="past" aria-label={t("Past events")}>
          {r.items.map((x, i) => {
            const event = x.event as { kind: string; subject?: string; at: number };
            const at = `${x.position.seq}.${x.position.nth ?? 0}`;
            return (
              <li key={at}>
                <input type="radio" name="past" id={`${id}-${at}`} value={at} defaultChecked={i === 0} />
                <label htmlFor={`${id}-${at}`}>{sayEvent(event.kind)}</label>
                {event.subject && <Reference subject={event.subject} plain />}
                <span className="muted small">
                  <Time at={event.at} />
                </span>
              </li>
            );
          })}
        </ul>
      )}
    </Loaded>
  );
}

function MadeUp(p: { definition: Definition }) {
  const listed = [...new Set((p.definition.on ?? []).flatMap((x) => (x.event ? [x.event] : x.schedule ? ["schedule"] : x.request ? ["request"] : [])))];
  const all = [...listed, ...Object.keys(events).filter((k) => !listed.includes(k))];
  const names: Record<string, string> = { schedule: t("Its schedule is due"), request: t("A web request arrives") };
  const request = p.definition.on?.find((x) => x.request)?.request;
  return (
    <div className="made-up">
      <SelectField name="kind" label={t("What happens")} options={all.map((k) => ({ value: k, name: names[k] ?? `${sayEvent(k)} (${k})` }))} />
      <TextField name="subject" label={t("What it is about")} hint={t("Such as ticket:k3f9. Conditions read it as event.subject.")} mono />
      <TextField name="data" label={t("Its data, as JSON")} hint={t("Conditions read it as event.data.")} rows={5} mono defaultValue={request ? JSON.stringify({ name: request, body: {} }, null, 2) : "{}"} />
    </div>
  );
}

type What = "say" | "act" | "result_of" | "output";
/** What one step does in the test. */
function StepChoice(p: { step: Step; runs: Run[] }) {
  const [what, setWhat] = useState<What>("say");
  const id = useId();
  const { step } = p;
  const name = step.name || step.id;
  const kind = kindOf(step);
  const choices: [What, string][] = [
    ["say", t("Only says what it would do")],
    ["act", kind === "command" ? t("Runs, on a machine") : t("Really does it")],
    ...(p.runs.length > 0 ? [["result_of", t("Uses the result of an earlier run")] as [What, string]] : []),
    ["output", t("Uses a result that I write")],
  ];
  return (
    <li>
      <div className="try-step">
        <label htmlFor={id}>
          <bdi>{name}</bdi> <span className="muted small">{kinds[kind]}</span>
        </label>
        <select className="inline-select" id={id} name={`how:${step.id}`} value={what} onChange={(e) => setWhat(e.target.value as What)}>
          {choices.map(([value, text]) => (
            <option key={value} value={value}>
              {text}
            </option>
          ))}
        </select>
      </div>
      {what === "act" && <p className="muted small">{t("It has its real effects, outside of the test too. It acts as you, and you need manage access here.")}</p>}
      {what === "result_of" && (
        <SelectField
          name={`run:${step.id}`}
          label={t("Which run")}
          options={p.runs.map((r) => ({ value: r.id, name: t("{state}, {when}", { state: runStates[r.state].name, when: relative(r.created_at) }) }))}
        />
      )}
      {/* What agents and people answer with is known, so nobody has to write it as data. */}
      {what === "output" && step.agent && <TextField name={`says:${step.id}`} label={t("What it reports at the end")} rows={3} required />}
      {what === "output" && step.ask && <SelectField name={`answers:${step.id}`} label={t("The answer")} options={(step.ask.options ?? []).map((o) => ({ value: o, name: o }))} />}
      {what === "output" && !step.agent && !step.ask && <TextField name={`output:${step.id}`} label={t("Its output, as JSON")} hint={t("Later steps read it as steps.{id}.output.", { id: step.id })} rows={3} mono defaultValue="{}" />}
    </li>
  );
}

/** What someone wrote as JSON, or nothing if it is not. */
function json(form: FormData, name: string): { value: unknown } | null {
  try {
    return { value: JSON.parse(String(form.get(name) || "null")) };
  } catch {
    return null;
  }
}

function TryForm(p: { detail: Detail; definition: Definition; text: string | undefined }) {
  const { workflow: w } = p.detail;
  const go = useNavigate();
  const considered = useSearchParams()[0].get("event");
  const d = p.definition;
  const byHand = d.on?.some((x) => x.by_hand) ?? false;
  const listens = d.on?.some((x) => x.event) ?? false;
  // What it would do with a ticket that is there, before anything happened that it listens for.
  const forTicket = d.on?.find((x) => x.event?.startsWith("ticket."))?.event;
  const past = useRead("workflows.past", { workflow: w.id, ...(p.text === undefined ? {} : { text: p.text }) }, listens);
  const [chosen, setSource] = useState<Source>();
  const source = chosen ?? (listens ? (forTicket && past.data?.items.length === 0 ? "ticket" : "past") : byHand ? "hand" : "sample");
  const [wrong, setWrong] = useState("");
  const send = useAct("workflows.try");
  // The first page has the latest runs.
  const runs = useRead("runs.list", { workflow: w.id }).data?.items.filter((r) => r.ended_at) ?? [];
  const inputs = d.inputs ?? [];
  const submit = async (form: FormData) => {
    let event: TryEvent | undefined;
    if (considered) event = { considered };
    else if (source === "past") {
      const [seq, nth] = String(form.get("past") ?? "").split(".");
      if (!seq) return setWrong(t("Choose an event first."));
      event = { past: { seq: Number(seq), nth: Number(nth) } };
    } else if (source === "ticket") {
      const subject = String(form.get("ticket") ?? "");
      const id = subject.slice("ticket:".length);
      if (!id) return setWrong(t("Choose a ticket first."));
      const { ticket } = await call("tickets.get", { ticket: id });
      event = { sample: { kind: forTicket ?? "", subject, place: `team:${ticket.team}`, data: { ticket: id, to: ticket.category, status: ticket.status, member: ticket.assignee ?? null } } };
    } else if (source === "sample") {
      const data = json(form, "data");
      if (!data) return setWrong(t("The data of the event is not JSON."));
      event = { sample: { kind: String(form.get("kind")), subject: String(form.get("subject") ?? ""), data: data.value } };
    }
    const steps: Record<string, TrialStep> = {};
    for (const s of d.steps ?? []) {
      const how = form.get(`how:${s.id}`) as What;
      if (how === "act") steps[s.id] = "act";
      if (how === "result_of") steps[s.id] = { result_of: String(form.get(`run:${s.id}`)) };
      if (how === "output" && s.agent) steps[s.id] = { output: { outcome: "done", summary: String(form.get(`says:${s.id}`)) } };
      else if (how === "output" && s.ask) steps[s.id] = { output: { answer: String(form.get(`answers:${s.id}`)) } };
      else if (how === "output") {
        const output = json(form, `output:${s.id}`);
        if (!output) return setWrong(t("The output of {step} is not JSON.", { step: s.name || s.id }));
        steps[s.id] = { output: output.value };
      }
    }
    setWrong("");
    send.mutate(
      { workflow: w.id, steps, inputs: inputsOf(inputs, form), ...(event ? { event } : {}), ...(p.text === undefined ? {} : { text: p.text }) },
      { onSuccess: (r) => void go(`/workflows/run/${r.id}`) },
    );
  };
  return (
    <form
      className="try"
      onSubmit={(e) => {
        e.preventDefault();
        if (!send.isPending) void submit(new FormData(e.currentTarget));
      }}
    >
      <Section title={t("What starts it")}>
        {considered ? (
          <p>
            {rich("The event you chose in what it considered. {other}", { other: <Link to={`/workflows/w/${w.id}/test`}>{t("Choose another")}</Link> })}
          </p>
        ) : (
          <>
            <fieldset className="workflows-choice">
              <legend className="unseen">{t("What starts it")}</legend>
              {(Object.keys(sources) as Source[])
                .filter((s) => (s === "past" ? listens : s === "ticket" ? forTicket : s === "hand" ? byHand : true))
                .map((s) => (
                  <button key={s} type="button" aria-pressed={source === s} onClick={() => setSource(s)}>
                    {sources[s]}
                  </button>
                ))}
            </fieldset>
            {source === "past" && <PastEvents workflow={w.id} text={p.text} />}
            {source === "ticket" && (
              <div className="made-up">
                <ThingsField name="ticket" label={t("Which ticket")} kinds={["ticket"]} one required />
              </div>
            )}
            {source === "sample" && <MadeUp definition={d} />}
          </>
        )}
        {inputs.length > 0 && (
          <div className="made-up">
            {inputs.map((i) => (
              <InputField key={i.name} input={i} />
            ))}
          </div>
        )}
      </Section>
      <Section title={t("What each step does")}>
        <ol className="try-steps">
          {(d.steps ?? []).map((s) => (
            <StepChoice key={s.id} step={s} runs={runs} />
          ))}
        </ol>
      </Section>
      <div className="workflows-fact-actions">
        <button type="submit" className="button" aria-busy={send.isPending}>
          <FlaskConical aria-hidden="true" />
          {t("Test workflow")}
        </button>
        <RefusalText error={send.error} />
        {wrong && (
          <p className="refusal" role="alert">
            {wrong}
          </p>
        )}
      </div>
    </form>
  );
}

function Before(p: { workflow: string }) {
  const [after, setAfter] = useState<string>();
  const read = useRead("workflows.tests", { workflow: p.workflow, ...(after ? { after } : {}) });
  if (!after && !read.data?.items.length) return null;
  return (
    <Section title={t("Tests before")}>
      <Loaded read={read}>
        {(r) => (
          <>
            <RunRows label={t("Tests before")} runs={r.items} />
            <More next={r.next} busy={read.isFetching} onMore={() => r.next && setAfter(r.next)} />
          </>
        )}
      </Loaded>
    </Section>
  );
}

export function TryIt(p: { detail: Detail }) {
  const { workflow: w, version } = p.detail;
  const given = (useLocation().state as { text?: string } | null)?.text;
  const text = given === version.text ? undefined : given;
  const checked = useRead("workflows.check", { place: w.place, text: text ?? "" }, text !== undefined);
  return (
    <>
      <p className="muted">{t("A test shows what the workflow would do, step by step. Nothing happens outside of it, unless you let a step act.")}</p>
      {text === undefined ? (
        <TryForm detail={p.detail} definition={version.definition} text={undefined} />
      ) : (
        <Loaded read={checked}>
          {(c) =>
            c.definition && c.problems.length === 0 ? (
              <>
                <p className="notice boxed">{t("This tests your text, which is not saved.")}</p>
                <TryForm detail={p.detail} definition={c.definition} text={text} />
              </>
            ) : (
              <Notice title={t("The text has mistakes")}>
                <p>{fromServer(c.problems[0]?.message ?? "")}</p>
              </Notice>
            )
          }
        </Loaded>
      )}
      <Before workflow={w.id} />
    </>
  );
}

/** Whether it would have started, and each condition for that. */
export function Conditions(p: { run: Run; definition: Definition }) {
  const trial = p.run.trial;
  if (!trial) return null;
  const acted = Object.values(trial.steps ?? {}).filter((x) => x === "act").length;
  return (
    <>
      <p className="notice boxed">{acted > 0 ? t("This was a test. Only the steps that were allowed to act did something outside of it.") : t("This was a test. Nothing outside of it changed.")}</p>
      <Section title={t("Would it start?")}>
        {trial.would_not ? (
          <StatusMark mark="crossed" tone="wait">
            {t("No, the test went on all the same")}
          </StatusMark>
        ) : (
          <StatusMark mark="done" tone="good">
            {t("Yes")}
          </StatusMark>
        )}
        <ul className="workflows-conditions">
          {trial.conditions.map((c) => {
            const on = c.trigger === undefined || c.trigger === null ? undefined : p.definition.on?.[c.trigger];
            // What a choice wrote is said by its name already.
            const read = on && readMoment(on);
            const written = !(read && !read.rest && c.when === on?.when);
            return (
              <li key={c.trigger ?? "all"} data-held={!c.why_not}>
                <span>{on ? triggerName(on) : t("For every start")}</span>
                {c.when && written && <code>{c.when}</code>}
                <span className="muted small">{c.why_not ? (read?.id === "label" && !written ? t("This ticket does not have that label") : fromServer(c.why_not)) : c.when ? t("This holds") : t("This fits")}</span>
              </li>
            );
          })}
        </ul>
      </Section>
    </>
  );
}

const shown = (v: unknown): string => (typeof v === "string" ? v : JSON.stringify(v, null, 2));
function Values(p: { of: unknown }) {
  const all = Object.entries((p.of ?? {}) as Record<string, unknown>).filter(([, v]) => v !== null && v !== undefined);
  if (all.length === 0) return null;
  // People know things by their names, not by their addresses.
  const value = (v: unknown) => (typeof v === "string" && /^[a-z]+:[\w/.-]+$/.test(v) ? <Reference subject={v} plain /> : <bdi>{shown(v)}</bdi>);
  return <Facts facts={all.map(([k, v]) => [k, <Fragment key={k}>{value(v)}</Fragment>])} />;
}

/** What a step would have done, with its values filled in. */
export function WouldDo(p: { step: StepRun }) {
  const { would } = p.step;
  if (!would) return null;
  const answer = (p.step.output as { answer?: unknown } | null | undefined)?.answer;
  const w = would.what as Partial<Step> & { act?: { op: string; input?: unknown } | null };
  let deed: ReactNode;
  if (w.act)
    deed = (
      <>
        <h3>{t(ops[w.act.op as OpName]?.title ?? w.act.op)}</h3>
        <Values of={w.act.input} />
      </>
    );
  else if (w.call)
    deed = (
      <>
        <pre className="output">{`${w.call.method ?? "GET"} ${w.call.url}`}</pre>
        {w.call.body !== undefined && w.call.body !== null && <pre className="output">{shown(w.call.body)}</pre>}
      </>
    );
  else if (w.ask)
    deed = (
      <>
        <p>
          <bdi>{w.ask.question}</bdi>
        </p>
        <p className="muted">{(w.ask.options ?? []).join(" / ")}</p>
        {typeof answer === "string" && <p className="muted small">{rich("The test goes on as if the answer were {answer}.", { answer: <bdi>{answer}</bdi> })}</p>}
      </>
    );
  else if (w.wait) deed = <p>{w.wait.event ? t("Wait until: {event}", { event: sayEvent(w.wait.event) }) : t("Wait for {time}", { time: duration((w.wait.minutes ?? 0) * 60_000) })}</p>;
  else if (w.workflow)
    deed = (
      <>
        <Reference subject={`workflow:${w.workflow.id}`} />
        <Values of={w.workflow.inputs} />
      </>
    );
  else if (w.agent)
    deed = (
      <Facts
        facts={[
          [t("Agent"), <Who key="a" id={w.agent.agent} />],
          [t("Task"), <bdi key="t">{w.agent.task}</bdi>],
        ]}
      />
    );
  else
    deed = (
      <>
        {w.deploy && <p>{rich("Deploy to {target}", { target: <bdi>{w.deploy.to}</bdi> })}</p>}
        {w.preview && <p>{t("Open a preview")}</p>}
        {w.run && <pre className="output">{w.run}</pre>}
        <Values of={w.env} />
      </>
    );
  return (
    <div className="would">
      {deed}
      {JSON.stringify(would.what).includes("{{ ") && <p className="muted small">{t("What is in {{ }} comes from a step that was not done.")}</p>}
      {would.cost > 0 && <p className="muted small">{would.usual ? t("It usually costs {amount}", { amount: dollars(would.cost) }) : t("It costs {amount} at most", { amount: dollars(would.cost) })}</p>}
    </div>
  );
}

/** What the run would cost, with what it did cost. */
export const expected = (steps: StepRun[]): number => steps.reduce((sum, s) => sum + (s.would?.cost ?? 0) + s.cost, 0);
