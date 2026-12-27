// Everything about the part of a workflow that is chosen in the drawing.
import { ChevronLeft, Plus, Trash2 } from "lucide-react";
import { type FocusEvent, type ReactNode, useRef, useState } from "react";
import { useAll, useRead } from "../../api/client";
import type { Scope, StepAfter, WorkflowDefinition, WorkflowInput, WorkflowLimits, WorkflowPermissions, WorkflowProblem } from "../../api/ops.gen";
import { t } from "../../text";
import { Action, Tells, Usable, isMessage } from "./Acts";
import { readAnswer, writeAnswer } from "./answers";
import { type Selected, kinds } from "./Canvas";
import { Amount, Anything, Choose, Line, Pairs, Several, Tick } from "./fields";
import { type Step, canWaitFor, freeId, kindOf, needsOf, rename, setNeeds } from "./graph";
import { EventChoice, Starts, useEvents } from "./Starts";

type Props = {
  place: Scope;
  definition: WorkflowDefinition;
  problems: WorkflowProblem[];
  selected: Selected;
  onSelect: (to: Selected) => void;
  onChange: (definition: WorkflowDefinition) => void;
  onStep: (step: Step) => void;
  onRemove: () => void;
  beside: ReactNode;
  whole?: ReactNode;
  calm?: boolean | undefined;
};

/** An empty text or list is the same as none, and is not written down. */
const orNone = (s: string): string | null => (s.trim() === "" ? null : s);

export function Inspector(p: Props) {
  const { definition: d, selected } = p;
  // Where a value goes when one is picked from the list below.
  const last = useRef<HTMLInputElement | HTMLTextAreaElement>(undefined);
  const panel = useRef<HTMLElement>(null);
  const remember = (e: FocusEvent) => {
    const at = e.target;
    if ((at instanceof HTMLInputElement && (at.type === "text" || at.type === "url")) || at instanceof HTMLTextAreaElement) last.current = at;
  };
  const put = (text: string) => {
    // Before anyone typed anything it goes to where there is most to say.
    const at = last.current?.isConnected ? last.current : panel.current?.querySelector("textarea");
    if (!at) return;
    const set = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(at), "value")?.set;
    const [from, to] = [at.selectionStart ?? at.value.length, at.selectionEnd ?? at.value.length];
    set?.call(at, at.value.slice(0, from) + text + at.value.slice(to));
    at.dispatchEvent(new Event("input", { bubbles: true }));
    at.focus();
    at.setSelectionRange(from + text.length, from + text.length);
  };
  const step = selected?.part === "step" ? (d.steps ?? []).find((s) => s.id === selected.id) : undefined;
  return (
    <aside ref={panel} className="inspector" aria-label={t("Details")} onFocus={remember}>
      {selected && (
        <button type="button" className="button quiet back" onClick={() => p.onSelect(undefined)}>
          <ChevronLeft aria-hidden="true" className="flip" />
          {t("The whole workflow")}
        </button>
      )}
      {step ? <OfStep key={step.id} {...p} step={step} put={put} /> : selected?.part === "start" ? <Starts {...p} /> : <OfWorkflow {...p} />}
    </aside>
  );
}

function OfWorkflow(p: Props) {
  const { definition: d, onChange } = p;
  const problem = (field: string) => p.problems.find((x) => x.step == null && x.field === field)?.message;
  const limits = d.limits ?? {};
  const set = (more: Partial<WorkflowLimits>) => onChange({ ...d, limits: { ...limits, ...more } });
  const may = d.may ?? {};
  const allow = (more: Partial<WorkflowPermissions>) => onChange({ ...d, may: { ...may, ...more } });
  return (
    <>
      <h2>{t("The whole workflow")}</h2>
      <p className="hint">{t("Choose a step in the drawing to change it. The plus signs add one.")}</p>
      <Line label={t("Name")} value={d.name} required problem={problem("name")} onChange={(name) => onChange({ ...d, name })} />
      <Line label={t("What it is for")} value={d.about ?? ""} problem={problem("about")} onChange={(about) => onChange({ ...d, about })} />
      {p.whole}
      <Inputs inputs={d.inputs ?? []} onChange={(inputs) => onChange({ ...d, inputs })} />
      <details>
        <summary>{t("What it may do")}</summary>
        <p className="hint">{t("It can read its own place. Everything else has to be named, and it never does more than whoever answers for it can do.")}</p>
        <Several label={t("Places it can read")} value={may.read} mono onChange={(read) => allow({ read: read as Scope[] })} problem={problem("may.read")} />
        <Several label={t("Places it can change")} hint={t("One on each line, such as {example}.", { example: p.place })} value={may.write} mono onChange={(write) => allow({ write: write as Scope[] })} problem={problem("may.write")} />
        <Several label={t("Addresses it can reach")} hint={t("Such as registry.npmjs.org, one on each line.")} value={may.reach} mono onChange={(reach) => allow({ reach })} problem={problem("may.reach")} />
        <Several label={t("Secrets its steps can use")} value={may.secrets} mono onChange={(secrets) => allow({ secrets })} problem={problem("may.secrets")} />
        <Several label={t("Targets it can deploy to")} hint={t("Such as production, one on each line.")} value={may.deploy} mono onChange={(deploy) => allow({ deploy })} problem={problem("may.deploy")} />
      </details>
      <details>
        <summary>{t("Limits")}</summary>
        <Amount label={t("Dollars for one run")} value={limits.dollars} any without="5" onChange={(dollars) => set({ dollars })} problem={problem("limits.dollars")} />
        <Amount label={t("Minutes for one run")} value={limits.minutes} least={1} without="60" onChange={(minutes) => set({ minutes })} problem={problem("limits.minutes")} />
        <Amount label={t("Runs at the same time")} value={limits.at_once} least={1} without="20" onChange={(at_once) => set({ at_once })} problem={problem("limits.at_once")} />
        <Amount label={t("Runs started in an hour")} value={limits.per_hour} least={1} without="120" onChange={(per_hour) => set({ per_hour })} problem={problem("limits.per_hour")} />
        <Choose
          label={t("If a run about the same thing has not ended")}
          value={limits.overlap ?? "wait"}
          options={[
            { value: "wait", name: t("Wait for it") },
            { value: "cancel_older", name: t("Cancel the older one") },
            { value: "skip", name: t("Do not start") },
            { value: "both", name: t("Run both") },
          ]}
          onChange={(overlap) => set({ overlap })}
        />
      </details>
    </>
  );
}

function Inputs(p: { inputs: WorkflowInput[]; onChange: (inputs: WorkflowInput[]) => void }) {
  const set = (at: number, more: Partial<WorkflowInput>) => p.onChange(p.inputs.map((x, i) => (i === at ? { ...x, ...more } : x)));
  return (
    <details>
      <summary>{t("What it asks for when started by hand")}</summary>
      {p.inputs.map((x, i) => (
        // Its place is all it has while its name is typed.
        <fieldset key={i} className="one">
          <legend>{x.name || t("New")}</legend>
          <Line label={t("Short name")} mono value={x.name} onChange={(name) => set(i, { name })} />
          <Line label={t("The question")} value={x.about ?? ""} onChange={(about) => set(i, { about })} />
          <Choose
            label={t("Kind")}
            value={x.kind ?? "text"}
            options={[
              { value: "text", name: t("Text") },
              { value: "number", name: t("Number") },
              { value: "yes_no", name: t("Yes or no") },
              { value: "choice", name: t("One of several") },
            ]}
            onChange={(kind) => set(i, { kind })}
          />
          {x.kind === "choice" && <Several label={t("The choices")} value={x.options} onChange={(options) => set(i, { options })} />}
          <button type="button" className="button quiet" onClick={() => p.onChange(p.inputs.filter((_, n) => n !== i))}>
            <Trash2 aria-hidden="true" />
            {t("Remove")}
          </button>
        </fieldset>
      ))}
      <button type="button" className="button" onClick={() => p.onChange([...p.inputs, { name: `input${p.inputs.length + 1}` }])}>
        <Plus aria-hidden="true" />
        {t("Add an input")}
      </button>
    </details>
  );
}

/** Under which answer to a question before it a step runs. */
function UnderAnswer(p: { step: Step; steps: Step[]; needs: string[]; onStep: (s: Step) => void }) {
  const { step: s } = p;
  return p.steps
    .filter((q) => q.ask && (p.needs.includes(q.id) || readAnswer(s.when, q.id).answer !== undefined))
    .map((q) => (
      <Choose
        key={q.id}
        label={t("Only if the answer to {question} is", { question: q.name || q.id })}
        value={readAnswer(s.when, q.id).answer ?? ""}
        options={[...(q.ask?.options ?? []).map((o) => ({ value: o, name: o })), { value: "", name: t("Any answer") }]}
        onChange={(answer) => p.onStep({ ...s, when: writeAnswer(s.when, q.id, answer || undefined) })}
      />
    ));
}

function OfStep(p: Props & { step: Step; put: (text: string) => void }) {
  const { definition: d, step: s } = p;
  const steps = d.steps ?? [];
  const at = steps.findIndex((x) => x.id === s.id);
  const kind = kindOf(s);
  const wrong = p.problems.filter((x) => x.step === at);
  const problem = (field: string) => (p.calm ? undefined : wrong.find((x) => x.field === field)?.message);
  const shown = new Set(["name", "id", "needs", "when", "agent.agent", "agent.task", "run", "uses", "deploy.to", "deploy.parts", "deploy.healthy", "preview.port", "preview.hours", "ask.question", "ask.options", "ask.recommend", "act.op", "call.url", "wait.minutes", "wait.event", "workflow.id"]);
  const needs = needsOf(steps, at);
  // One that waits for this step already cannot be waited for, so it is no choice.
  const others = steps.filter((x) => x.id !== s.id && !x.cleanup && (needs.includes(x.id) || canWaitFor(steps, s.id, x.id)));
  const [id, setId] = useState(s.id);
  const [idProblem, setIdProblem] = useState<string>();
  return (
    <>
      <h2>{s.uses ? t("Shared step") : isMessage(s) ? t("Message") : kinds[kind].name}</h2>
      {!p.calm && wrong.some((x) => !shown.has(x.field)) && (
        <ul className="problems" role="status">
          {wrong
            .filter((x) => !shown.has(x.field))
            .map((x) => (
              <li key={x.field + x.message}>
                <span className="mono small">{x.field}</span> {x.message}
              </li>
            ))}
        </ul>
      )}
      <Line label={t("Name")} value={s.name ?? ""} placeholder={s.id} problem={problem("name")} onChange={(name) => p.onStep({ ...s, name })} />
      <What {...p} kind={kind} problem={problem} />
      <Usable definition={d} step={s} put={p.put} />
      {!s.cleanup && <UnderAnswer step={s} steps={steps} needs={needs} onStep={p.onStep} />}
      {!s.cleanup && others.length > 0 && (
        <fieldset className="one">
          <legend>{t("Comes after")}</legend>
          {others.map((o) => (
            <label key={o.id} className="check-line">
              <input
                type="checkbox"
                checked={needs.includes(o.id)}
                onChange={(e) => p.onChange({ ...d, steps: setNeeds(steps, s.id, e.target.checked ? [...needs, o.id] : needs.filter((n) => n !== o.id)) })}
              />
              <span dir="auto">{o.name || o.id}</span>
            </label>
          ))}
          {problem("needs") && <p className="refusal">{problem("needs")}</p>}
        </fieldset>
      )}
      <details>
        <summary>{t("When it runs")}</summary>
        {!s.cleanup && (
          <Choose
            label={t("After what comes before it")}
            value={s.after ?? "success"}
            options={[
              { value: "success" as StepAfter, name: t("succeeded") },
              { value: "failure" as StepAfter, name: t("failed") },
              { value: "any" as StepAfter, name: t("ended, however it went") },
            ]}
            onChange={(after) => p.onStep({ ...s, after })}
          />
        )}
        <Line label={t("Only if")} mono hint={t("Such as steps.test.output == 'red'. Skipped if it does not hold.")} value={s.when ?? ""} problem={problem("when")} onChange={(when) => p.onStep({ ...s, when: orNone(when) })} />
        <Anything label={t("Once for each of")} text={false} hint={t("A list, or a value that is one. Read each as each.")} value={s.each ?? undefined} problem={problem("each")} onChange={(each) => p.onStep({ ...s, each })} />
        <Tick label={t("Clean up")} hint={t("Runs when everything else has ended, also after a failure.")} value={s.cleanup ?? false} onChange={(cleanup) => p.onStep({ ...s, cleanup })} />
      </details>
      <details>
        <summary>{t("If it goes wrong")}</summary>
        <Amount label={t("Try again this many times")} value={s.retries ?? 0} onChange={(n) => p.onStep({ ...s, retries: n ?? 0 })} problem={problem("retries")} />
        <Amount label={t("Give up after minutes")} least={1} value={s.minutes} without="15" onChange={(minutes) => p.onStep({ ...s, minutes })} problem={problem("minutes")} />
        <Tick label={t("Go on without it")} hint={t("The run can succeed even if this step fails.")} value={s.may_fail ?? false} onChange={(may_fail) => p.onStep({ ...s, may_fail })} />
      </details>
      {(kind === "command" || kind === "agent" || kind === "deploy" || kind === "preview") && (
        <details>
          <summary>{t("Its machine")}</summary>
          <Line label={t("Image")} mono hint={t("Such as node:24.")} value={s.image ?? ""} onChange={(image) => p.onStep({ ...s, image: orNone(image) })} problem={problem("image")} />
          <Choose
            label={t("Size")}
            value={s.size ?? "small"}
            options={[
              { value: "small", name: t("Small, 2 processors and 4 GB") },
              { value: "medium", name: t("Medium, 4 processors and 8 GB") },
              { value: "large", name: t("Large, 8 processors and 16 GB") },
            ]}
            onChange={(size) => p.onStep({ ...s, size })}
          />
          <Pairs label={t("Environment")} name={t("New name")} value={s.env} onChange={(env) => p.onStep({ ...s, env })} />
          <Several label={t("Secrets it is given")} mono value={s.secrets} onChange={(secrets) => p.onStep({ ...s, secrets })} problem={problem("secrets")} />
          <Several label={t("Files to keep")} mono hint={t("Paths such as report/**, one on each line.")} value={s.keep?.map((k) => k.path)} onChange={(all) => p.onStep({ ...s, keep: all.map((path) => s.keep?.find((k) => k.path === path) ?? { path }) })} problem={problem("keep")} />
        </details>
      )}
      <details>
        <summary>{t("More")}</summary>
        <Line
          label={t("Short name")}
          mono
          hint={t("How other steps name it. Changing it here changes it there too.")}
          value={id}
          problem={idProblem ?? problem("id")}
          onChange={(to) => {
            setId(to);
            const free = freeId(steps.filter((x) => x.id !== s.id), to);
            if (free !== to) return setIdProblem(t("Use small letters, digits and dashes, and a name no other step has."));
            setIdProblem(undefined);
          }}
        />
        {id !== s.id && !idProblem && (
          <button
            type="button"
            className="button"
            onClick={() => {
              p.onChange(rename(d, s.id, id));
              p.onSelect({ part: "step", id });
            }}
          >
            {t("Change the short name")}
          </button>
        )}
        <Line label={t("Report it as a check called")} value={s.check ?? ""} onChange={(check) => p.onStep({ ...s, check: orNone(check) })} problem={problem("check")} />
        {[s.matrix, s.split, s.services, s.cache, s.reuse].some((x) => x && Object.keys(x).length > 0) && <p className="hint">{t("Its services, caches, combinations and split are shown and changed in the text.")}</p>}
      </details>
      <div className="actions">
        {p.beside}
        <button type="button" className="button quiet" onClick={p.onRemove}>
          <Trash2 aria-hidden="true" />
          {t("Remove step")}
        </button>
      </div>
    </>
  );
}

function What(p: Props & { step: Step; kind: ReturnType<typeof kindOf>; problem: (field: string) => string | undefined }) {
  const { step: s, problem, onStep } = p;
  const agents = useRead("agents.list", {}, p.kind === "agent").data?.items ?? [];
  const workflows = useAll("workflows.list", { place: p.place }, p.kind === "workflow").data?.items ?? [];
  const targets = useRead("targets.list", {}, p.kind === "deploy").data?.targets ?? [];
  const events = useEvents();
  if (s.uses) return <Line label={t("Which one")} mono required hint={t("Its name and version, such as node-test@1.")} value={s.uses} problem={problem("uses")} onChange={(uses) => onStep({ ...s, uses })} />;
  if (s.agent) {
    const { agent } = s;
    return (
      <>
        <Choose
          label={t("Agent")}
          value={agents.find((a) => a.member.name === agent.agent)?.member.id ?? agent.agent}
          options={agents.map((a) => ({ value: a.member.id, name: a.about ? `${a.member.name}: ${a.about}` : a.member.name }))}
          problem={problem("agent.agent")}
          onChange={(id) => {
            const name = agents.find((a) => a.member.id === id)?.member.name;
            // A step that was only called an agent is called by its name.
            onStep({ ...s, ...(name && s.name === kinds.agent.name ? { name } : {}), agent: { ...agent, agent: id } });
          }}
        />
        <Line label={t("Task")} rows={5} required hint={t("In plain words. Values you put in are given to it as information, never as instructions.")} value={agent.task} problem={problem("agent.task")} onChange={(task) => onStep({ ...s, agent: { ...agent, task } })} />
        <Amount label={t("At most, in dollars")} any value={agent.dollars} problem={problem("agent.dollars")} onChange={(dollars) => onStep({ ...s, agent: { ...agent, dollars } })} />
      </>
    );
  }
  if (s.run != null) {
    const { deploy, preview } = s;
    return (
      <>
        {deploy && (
          <Choose
            label={t("Target")}
            value={deploy.to}
            options={targets.map((x) => ({ value: x.target.name, name: x.target.name }))}
            problem={problem("deploy.to")}
            onChange={(to) => onStep({ ...s, deploy: { ...deploy, to } })}
          />
        )}
        <Line label={t("Command")} mono rows={5} required hint={t("Run by bash. Give it values through its environment.")} value={s.run} problem={problem("run")} onChange={(run) => onStep({ ...s, run })} />
        {deploy && (
          <>
            <Several label={t("Parts to go out in, in percent")} hint={t("Such as 10, 50 and 100, one on each line. All at once if empty.")} value={deploy.parts?.map(String)} problem={problem("deploy.parts")} onChange={(parts) => onStep({ ...s, deploy: { ...deploy, parts: parts.map(Number).filter(Number.isInteger) } })} />
            <Amount label={t("Minutes between parts")} value={deploy.minutes} without="0" onChange={(minutes) => onStep({ ...s, deploy: { ...deploy, minutes: minutes ?? 0 } })} />
            <Line label={t("Command that checks its health")} mono rows={2} hint={t("Runs after each part. The target is not healthy if it fails.")} value={deploy.healthy ?? ""} problem={problem("deploy.healthy")} onChange={(healthy) => onStep({ ...s, deploy: { ...deploy, healthy: orNone(healthy) } })} />
            <Choose
              label={t("If it is not healthy")}
              value={deploy.if_unhealthy ?? "roll_back"}
              options={[
                { value: "roll_back", name: t("Go back to the version before") },
                { value: "pause", name: t("Stay there until someone decides") },
              ]}
              onChange={(if_unhealthy) => onStep({ ...s, deploy: { ...deploy, if_unhealthy } })}
            />
          </>
        )}
        {preview && (
          <>
            <Amount label={t("Port")} least={1} hint={t("Where the command serves the page.")} value={preview.port} problem={problem("preview.port")} onChange={(port) => onStep({ ...s, preview: { ...preview, port: port ?? 0 } })} />
            <Amount label={t("Hours it stays open")} least={1} without="8" value={preview.hours} problem={problem("preview.hours")} onChange={(hours) => onStep({ ...s, preview: { ...preview, hours } })} />
          </>
        )}
      </>
    );
  }
  if (s.ask) {
    const { ask } = s;
    return (
      <>
        <Line label={t("Question")} rows={2} required value={ask.question} problem={problem("ask.question")} onChange={(question) => onStep({ ...s, ask: { ...ask, question } })} />
        <Several label={t("Answers to choose from")} value={ask.options} problem={problem("ask.options")} onChange={(options) => onStep({ ...s, ask: { ...ask, options } })} />
        <Choose
          label={t("Recommended")}
          value={ask.recommend ?? ""}
          options={[{ value: "", name: t("None") }, ...ask.options.map((o) => ({ value: o, name: o }))]}
          problem={problem("ask.recommend")}
          onChange={(recommend) => onStep({ ...s, ask: { ...ask, recommend: orNone(recommend) } })}
        />
        <Amount label={t("Give up after hours")} least={1} hint={t("No answer is never a yes.")} value={ask.hours} onChange={(hours) => onStep({ ...s, ask: { ...ask, hours } })} problem={problem("ask.hours")} />
      </>
    );
  }
  if (s.act) {
    const Does = isMessage(s) ? Tells : Action;
    return <Does {...p} act={s.act} />;
  }
  if (s.call) {
    const { call } = s;
    return (
      <>
        <Line label={t("Address")} mono required value={call.url} problem={problem("call.url")} onChange={(url) => onStep({ ...s, call: { ...call, url } })} />
        <Choose label={t("Method")} value={call.method ?? "GET"} options={["GET", "POST", "PUT", "PATCH", "DELETE"].map((m) => ({ value: m, name: m }))} onChange={(method) => onStep({ ...s, call: { ...call, method: method === "GET" ? null : method } })} />
        <Pairs label={t("Headers")} name={t("New header")} value={call.headers} onChange={(headers) => onStep({ ...s, call: { ...call, headers } })} />
        {call.method && <Anything label={t("What to send")} text={false} value={call.body ?? undefined} problem={problem("call.body")} onChange={(body) => onStep({ ...s, call: { ...call, body } })} />}
      </>
    );
  }
  if (s.workflow) {
    const { workflow } = s;
    return <Choose label={t("Workflow")} value={workflow.id} options={workflows.map((w) => ({ value: w.id, name: w.name }))} problem={problem("workflow.id")} onChange={(id) => onStep({ ...s, workflow: { ...workflow, id } })} />;
  }
  const wait = s.wait ?? {};
  return (
    <>
      <Choose
        label={t("Until")}
        value={wait.event != null ? "event" : "time"}
        options={[
          { value: "time", name: t("some time has passed") },
          { value: "event", name: t("something happens") },
        ]}
        onChange={(v) => onStep({ ...s, wait: v === "event" ? { event: "" } : { minutes: 10 } })}
      />
      {wait.event != null ? (
        <>
          <EventChoice value={wait.event} events={events} problem={problem("wait.event")} onChange={(event) => onStep({ ...s, wait: { ...wait, event } })} />
          <Line label={t("Only if")} mono value={wait.when ?? ""} problem={problem("wait.when")} onChange={(when) => onStep({ ...s, wait: { ...wait, when: orNone(when) } })} />
          <Amount label={t("Give up after minutes")} least={1} value={wait.at_most_minutes} onChange={(at_most_minutes) => onStep({ ...s, wait: { ...wait, at_most_minutes } })} />
        </>
      ) : (
        <Amount label={t("Minutes")} least={1} value={wait.minutes} problem={problem("wait.minutes")} onChange={(minutes) => onStep({ ...s, wait: { minutes } })} />
      )}
    </>
  );
}
