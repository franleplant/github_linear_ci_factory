// Everything about the part of a workflow that is chosen in the drawing.
import { ChevronLeft, Plus, Trash2 } from "lucide-react";
import { type FocusEvent, type ReactNode, useRef, useState } from "react";
import { type Shape, titleOf, useAll, useCatalog, useRead } from "../../api/client";
import type { ActStep, OpName, Scope, StepAfter, WorkflowDefinition, WorkflowInput, WorkflowLimits, WorkflowPermissions, WorkflowProblem, WorkflowTrigger } from "../../api/ops.gen";
import { t } from "../../text";
import { type Option, Picker, usePlaces } from "../../ui";
import { type Selected, kinds, sayTrigger } from "./Canvas";
import { Amount, Anything, Choose, Line, Pairs, Several, Tick } from "./fields";
import { type Step, before, canWaitFor, freeId, kindOf, needsOf, rename, setNeeds } from "./graph";
import { saySchedule } from "../workflows/schedule";
import { areaName, areas } from "./tools";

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
};

/** An empty text or list is the same as none, and is not written down. */
const orNone = (s: string): string | null => (s.trim() === "" ? null : s);

export function Inspector(p: Props) {
  const { definition: d, selected } = p;
  // Where a value goes when one is picked from the list below.
  const last = useRef<HTMLInputElement | HTMLTextAreaElement>(undefined);
  const remember = (e: FocusEvent) => {
    const at = e.target;
    if ((at instanceof HTMLInputElement && (at.type === "text" || at.type === "url")) || at instanceof HTMLTextAreaElement) last.current = at;
  };
  const put = (text: string) => {
    const at = last.current;
    if (!at?.isConnected) return;
    const set = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(at), "value")?.set;
    const [from, to] = [at.selectionStart ?? at.value.length, at.selectionEnd ?? at.value.length];
    set?.call(at, at.value.slice(0, from) + text + at.value.slice(to));
    at.dispatchEvent(new Event("input", { bubbles: true }));
    at.focus();
    at.setSelectionRange(from + text.length, from + text.length);
  };
  const step = selected?.part === "step" ? (d.steps ?? []).find((s) => s.id === selected.id) : undefined;
  return (
    <aside className="inspector" aria-label={t("Details")} onFocus={remember}>
      {selected && (
        <button type="button" className="button quiet back" onClick={() => p.onSelect(undefined)}>
          <ChevronLeft aria-hidden="true" className="flip" />
          {t("The whole workflow")}
        </button>
      )}
      {step ? <OfStep key={step.id} {...p} step={step} put={put} /> : selected?.part === "start" ? <OfStart {...p} /> : <OfWorkflow {...p} />}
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

type Source = "event" | "service" | "schedule" | "request" | "by_hand" | "called";
/** What connected services say happened. */
const ARRIVED = "connection.received";
const sourceOf = (x: WorkflowTrigger): Source => (x.event === ARRIVED ? "service" : x.event != null ? "event" : x.schedule != null ? "schedule" : x.request != null ? "request" : x.called ? "called" : "by_hand");
const newTrigger: Record<Source, WorkflowTrigger> = { event: { event: "" }, service: { event: ARRIVED }, schedule: { schedule: "0 9 * * 1-5" }, request: { request: "hook", signed_with: "" }, by_hand: { by_hand: true }, called: { called: true } };
const sources: { value: Source; name: string }[] = [
  { value: "event", name: t("Something happens in Plumbline") },
  { value: "service", name: t("Something happens in a connected service") },
  { value: "schedule", name: t("At certain times") },
  { value: "request", name: t("Another service calls") },
  { value: "by_hand", name: t("Someone starts it") },
  { value: "called", name: t("Another workflow runs it") },
];

/** Every kind of event there is, with what each means. */
function useEvents(): Option[] {
  return (useCatalog().data?.events ?? []).map((e) => ({ value: e.kind, name: e.kind, note: e.about }));
}
function OfStart(p: Props) {
  const { definition: d } = p;
  const on = d.on ?? [];
  const events = useEvents();
  const places = usePlaces();
  const set = (next: WorkflowTrigger[]) => p.onChange({ ...d, on: next });
  return (
    <>
      <h2>{t("What starts it")}</h2>
      {on.length === 0 && <p className="hint">{t("Nothing starts it yet. Any one of the things you add here does.")}</p>}
      {on.map((x, i) => {
        const source = sourceOf(x);
        const one = (more: Partial<WorkflowTrigger>) => set(on.map((y, n) => (n === i ? { ...y, ...more } : y)));
        const problem = (field: string) => p.problems.find((q) => q.step == null && (q.field === `on.${field}` || q.field === field) && on.length === 1)?.message;
        return (
          <fieldset key={i} className="one">
            <legend dir="auto">{sayTrigger(x)}</legend>
            <Choose label={t("When")} value={source} options={sources} onChange={(v) => set(on.map((y, n) => (n === i ? newTrigger[v] : y)))} />
            {source === "event" && (
              <>
                <EventChoice value={x.event ?? ""} events={events} onChange={(event) => one({ event })} problem={problem("event")} />
                <Choose label={t("Where")} options={[{ value: "", name: t("Where it belongs") }, { value: "org", name: t("The whole organization") }, ...places]} value={x.place ?? ""} onChange={(place) => one({ place: orNone(place) as Scope | null, everywhere: place === "org" })} />
                {!x.place?.startsWith("repo:") && (
                  <Tick label={t("Everywhere inside of it too")} hint={t("For the organization: every team, repository and channel that everyone can read. For a team: the teams inside it.")} value={x.everywhere ?? false} onChange={(everywhere) => one({ everywhere })} />
                )}
              </>
            )}
            {source === "service" && <OfService x={x} onChange={one} />}
            {source === "schedule" && (
              <>
                <Line label={t("At")} mono hint={t("Minute, hour, day of the month, month, day of the week. 0 9 * * 1-5 is nine o'clock from Monday to Friday.")} value={x.schedule ?? ""} onChange={(schedule) => one({ schedule })} problem={problem("schedule")} />
                {x.schedule && !problem("schedule") && <p className="small">{saySchedule(x.schedule, x.zone)}</p>}
                <Line label={t("Time zone")} mono suggest={Intl.supportedValuesOf("timeZone")} value={x.zone ?? ""} placeholder={t("UTC")} onChange={(zone) => one({ zone: orNone(zone) })} problem={problem("zone")} />
              </>
            )}
            {source === "request" && (
              <>
                <Line label={t("Name at the end of its address")} mono value={x.request ?? ""} onChange={(request) => one({ request })} problem={problem("request")} />
                <Line label={t("Secret that its requests are signed with")} mono value={x.signed_with ?? ""} onChange={(signed_with) => one({ signed_with })} problem={problem("signed_with")} />
              </>
            )}
            {source === "by_hand" && (
              <Tick label={t("Lends its access")} hint={t("Whoever starts it can do through it what they could not do themselves.")} value={x.lends_access ?? false} onChange={(lends_access) => one({ lends_access })} />
            )}
            <Line label={t("Only if")} mono hint={t("Such as event.by == 'person', so that work by agents and workflows does not start it. Always if empty.")} value={x.when ?? ""} onChange={(when) => one({ when: orNone(when) })} problem={problem("when")} />
            <button type="button" className="button quiet" onClick={() => set(on.filter((_, n) => n !== i))}>
              <Trash2 aria-hidden="true" />
              {t("Remove")}
            </button>
          </fieldset>
        );
      })}
      <button type="button" className="button" onClick={() => set([...on, { event: "" }])}>
        <Plus aria-hidden="true" />
        {on.length ? t("Add another") : t("Add a start")}
      </button>
    </>
  );
}
/** A connection, and what has to happen there. Anything else can still be written as a condition. */
function OfService(p: { x: WorkflowTrigger; onChange: (more: Partial<WorkflowTrigger>) => void }) {
  const { x } = p;
  const all = useRead("connections.list", {}).data?.items ?? [];
  const id = x.place?.startsWith("connection:") ? x.place.slice("connection:".length) : "";
  const examples = useRead("connections.services", {}).data?.items.find((s) => s.id === all.find((c) => c.id === id)?.service)?.examples ?? [];
  const kind = /^event\.data\.kind == '([^']*)'$/.exec(x.when ?? "")?.[1];
  if (all.length === 0) return <p className="hint">{t("No service is connected yet. Connect one under Agents, Connections.")}</p>;
  return (
    <>
      <Choose
        label={t("Which service")}
        value={id}
        options={[...(id ? [] : [{ value: "", name: t("Choose one") }]), ...all.map((c) => ({ value: c.id, name: c.name }))]}
        onChange={(v) => p.onChange({ place: `connection:${v}` as Scope })}
      />
      {(kind != null || !x.when) && (
        <Line label={t("What happens there")} mono suggest={examples} hint={examples.length ? t("In the service's own words, such as {examples}. Anything if empty.", { examples: examples.join(", ") }) : undefined} value={kind ?? ""} onChange={(v) => p.onChange({ when: v.trim() ? `event.data.kind == '${v.trim().replaceAll("'", "")}'` : null })} />
      )}
    </>
  );
}
function EventChoice(p: { value: string; events: Option[]; onChange: (event: string) => void; problem?: string | undefined }) {
  const about = p.events.find((e) => e.value === p.value)?.note;
  return (
    <div className="agents-chosen">
      {p.value && (
        <p>
          <span className="mono">{p.value}</span> {about && <span className="small muted">{about}</span>}
        </p>
      )}
      <Picker label={p.value ? t("Choose another event") : t("Which event")} options={p.events} onPick={p.onChange} />
      {p.problem && <p className="refusal">{p.problem}</p>}
    </div>
  );
}

function OfStep(p: Props & { step: Step; put: (text: string) => void }) {
  const { definition: d, step: s } = p;
  const steps = d.steps ?? [];
  const at = steps.findIndex((x) => x.id === s.id);
  const kind = kindOf(s);
  const wrong = p.problems.filter((x) => x.step === at);
  const problem = (field: string) => wrong.find((x) => x.field === field)?.message;
  const shown = new Set(["name", "id", "needs", "when", "agent.agent", "agent.task", "run", "uses", "deploy.to", "deploy.parts", "deploy.healthy", "preview.port", "preview.hours", "ask.question", "ask.options", "act.op", "call.url", "wait.minutes", "wait.event", "workflow.id"]);
  const needs = needsOf(steps, at);
  // One that waits for this step already cannot be waited for, so it is no choice.
  const others = steps.filter((x) => x.id !== s.id && !x.cleanup && (needs.includes(x.id) || canWaitFor(steps, s.id, x.id)));
  const [id, setId] = useState(s.id);
  const [idProblem, setIdProblem] = useState<string>();
  return (
    <>
      <h2>{s.uses ? t("Shared step") : kinds[kind].name}</h2>
      {wrong.some((x) => !shown.has(x.field)) && (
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
          onChange={(id) => onStep({ ...s, agent: { ...agent, agent: id } })}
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
        <Amount label={t("Give up after hours")} least={1} hint={t("No answer is never a yes.")} value={ask.hours} onChange={(hours) => onStep({ ...s, ask: { ...ask, hours } })} problem={problem("ask.hours")} />
      </>
    );
  }
  if (s.act) return <Action act={s.act} problem={problem} onChange={(act) => onStep({ ...s, act })} />;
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

const isText = (x: Shape | undefined) => x?.type === "string" || (Array.isArray(x?.type) && x.type.includes("string"));
/** Any operation, with a field for each thing it asks for. */
function Action(p: { act: ActStep; problem: (field: string) => string | undefined; onChange: (act: ActStep) => void }) {
  const catalog = useCatalog().data;
  const shape = catalog?.ops.find((o) => o.name === p.act.op)?.input;
  const input = (p.act.input ?? {}) as Record<string, unknown>;
  const [more, setMore] = useState<string[]>([]);
  const names = Object.keys(shape?.properties ?? {});
  const shown = names.filter((n) => shape?.required?.includes(n) || n in input || more.includes(n));
  const left = names.filter((n) => !shown.includes(n));
  const options = areas.flatMap(({ area, all }) => all.map((op) => ({ value: op, name: `${areaName(area)}: ${titleOf(op)}`, note: op })));
  const set = (name: string, value: unknown) => {
    const { [name]: _, ...rest } = input;
    p.onChange({ ...p.act, input: value === undefined ? rest : { ...rest, [name]: value } });
  };
  const chosen = options.find((o) => o.value === p.act.op);
  return (
    <>
      <div className="agents-chosen">
        {p.act.op && <p>{chosen?.name ?? <span className="mono">{p.act.op}</span>}</p>}
        <Picker label={p.act.op ? t("Choose another action") : t("What to do")} options={options} onPick={(op) => p.onChange({ op: op as OpName, input: {} })} />
        {p.problem("act.op") && <p className="refusal">{p.problem("act.op")}</p>}
      </div>
      {shown.map((n) => (
        <Anything key={`${p.act.op} ${n}`} label={n.replaceAll("_", " ")} hint={shape?.properties?.[n]?.description} text={isText(shape?.properties?.[n])} required={shape?.required?.includes(n) ?? false} value={input[n]} onChange={(v) => set(n, v)} />
      ))}
      {left.length > 0 && <Picker label={t("Say more")} options={left.map((n) => ({ value: n, name: n.replaceAll("_", " "), ...(shape?.properties?.[n]?.description ? { note: shape.properties[n]?.description ?? "" } : {}) }))} onPick={(n) => setMore([...more, n])} />}
      {p.problem("act.input") && <p className="refusal">{p.problem("act.input")}</p>}
    </>
  );
}

/** The values this step can use, to put where the cursor was. */
function Usable(p: { definition: WorkflowDefinition; step: Step; put: (text: string) => void }) {
  const catalog = useCatalog().data;
  const d = p.definition;
  const kinds = [...new Set((d.on ?? []).map((x) => x.event).filter((e): e is string => Boolean(e)))];
  const data = kinds.flatMap((k) => Object.keys(catalog?.events.find((e) => e.kind === k)?.data.properties ?? {}));
  const earlier = before(d.steps ?? [], p.step.id);
  const all = [
    ...(kinds.length ? ["event.subject", "event.actor", "event.by", ...new Set(data.map((x) => `event.data.${x}`))] : []),
    ...(d.inputs ?? []).map((i) => `inputs.${i.name}`),
    ...(d.steps ?? []).filter((s) => earlier.has(s.id)).map((s) => `steps.${s.id}.output${s.agent ? ".summary" : s.ask ? ".answer" : ""}`),
    ...(p.step.each != null ? ["each"] : []),
  ];
  if (all.length === 0) return null;
  return (
    <details>
      <summary>{t("Values you can use")}</summary>
      <p className="hint">{t("Choose one to put it where you were typing.")}</p>
      <div className="usable">
        {all.map((x) => (
          <button key={x} type="button" className="button mono" onClick={() => p.put(`{{ ${x} }}`)}>
            {x}
          </button>
        ))}
      </div>
    </details>
  );
}
