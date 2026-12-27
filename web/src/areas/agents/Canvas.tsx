// A workflow as a drawing that can be changed (WF-1). What starts it is at the top, and steps
// hang below what they wait for. The same workflow as text says the same thing.
import { Bot, CalendarClock, CircleHelp, Eye, Globe, Hourglass, Laptop, type LucideIcon, MessageSquare, Plus, Redo2, Rocket, SquareTerminal, Undo2, Workflow as WorkflowIcon, Zap } from "lucide-react";
import { type PointerEvent, type ReactNode, useEffect, useRef, useState } from "react";
import { titleOf, useRead } from "../../api/client";
import { type OpName, type Scope, type StepKind, type StepState, type WorkflowDefinition, type WorkflowProblem, type WorkflowTrigger, ops } from "../../api/ops.gen";
import { duration, list, plural, t } from "../../text";
import { Menu, StatusMark } from "../../ui";
import { Inspector } from "./Inspector";
import { type Step, canWaitFor, change, draw, freeId, insertAfter, insertBeside, kindOf, needsOf, pathOf, remove, setNeeds, size } from "./graph";
import { isMessage, newMessage, sayValues } from "./Acts";
import { readAnswer } from "./answers";
import { sayEvent, sayTrigger } from "./moments";
import { StepMark } from "./parts";

export const kinds: Record<StepKind, { name: string; about: string; icon: LucideIcon; new: () => Partial<Step> }> = {
  agent: { name: t("Agent"), about: t("Hands a task to an agent"), icon: Bot, new: () => ({ agent: { agent: "", task: "" } }) },
  command: { name: t("Command"), about: t("Runs on an isolated machine"), icon: SquareTerminal, new: () => ({ run: "" }) },
  deploy: { name: t("Deployment"), about: t("Puts a version where people use it"), icon: Rocket, new: () => ({ run: "", deploy: { to: "" } }) },
  preview: { name: t("Preview"), about: t("Keeps a copy running for people to try"), icon: Eye, new: () => ({ run: "", preview: { port: 3000 } }) },
  workbench: { name: t("Workbench"), about: t("What people get who open a workbench"), icon: Laptop, new: () => ({ workbench: {} }) },
  ask: { name: t("Question"), about: t("Waits for a person to decide"), icon: CircleHelp, new: () => ({ ask: { question: "", options: [t("Yes"), t("No")] } }) },
  act: { name: t("Action"), about: t("Does something in Plumbline"), icon: Zap, new: () => ({ act: { op: "", input: {} } }) },
  call: { name: t("Call"), about: t("Asks another service"), icon: Globe, new: () => ({ call: { url: "https://" } }) },
  wait: { name: t("Wait"), about: t("Until a time or an event"), icon: Hourglass, new: () => ({ wait: { minutes: 10 } }) },
  workflow: { name: t("Workflow"), about: t("Runs another workflow"), icon: WorkflowIcon, new: () => ({ workflow: { id: "" } }) },
};

/** The answers under which a step runs. */
const answersFor = (s: Step, steps: Step[]): string[] => steps.flatMap((q) => (q.ask ? (readAnswer(s.when, q.id).answer ?? []) : []));
const begun = (s: string) => s.charAt(0).toLocaleUpperCase() + s.slice(1);
function sayStep(s: Step, agents: Map<string, string>, steps: Step[]): string {
  const agent = s.agent && (agents.get(s.agent.agent) ?? s.agent.agent);
  if (s.agent) return [agent === s.name ? "" : agent, sayValues(s.agent.task.trim(), steps).split("\n")[0]].filter(Boolean).join(": ") || t("No agent chosen yet");
  if (s.uses) return s.uses;
  if (isMessage(s)) return begun(sayValues(String((s.act?.input as { text?: string } | undefined)?.text ?? ""), steps)) || t("Nothing to say yet");
  if (s.deploy) return s.deploy.to ? t("To {target}", { target: s.deploy.to }) : t("No target chosen yet");
  if (s.workbench) return t("For whoever opens one");
  if (s.run != null) return s.run.trim().split("\n")[0] || t("No command yet");
  if (s.ask) return s.ask.question || t("No question yet");
  if (s.act) return s.act.op in ops ? titleOf(s.act.op as OpName) : s.act.op || t("Nothing chosen yet");
  if (s.call) return `${s.call.method ?? "GET"} ${s.call.url}`;
  if (s.workflow) return s.workflow.id || t("No workflow chosen yet");
  if (s.wait?.event) return sayEvent(s.wait.event);
  return duration((s.wait?.minutes ?? 0) * 60_000);
}

export type Selected = { part: "start" } | { part: "step"; id: string } | undefined;
type Props = {
  /** Where the workflow is or will be, such as `team:core`. */
  place: Scope;
  definition: WorkflowDefinition;
  problems?: WorkflowProblem[];
  /** Without it, the drawing is only shown. */
  onChange?: (definition: WorkflowDefinition) => void;
  /** Said about the whole workflow, where nothing in the drawing is chosen. */
  whole?: ReactNode;
  /** Someone is still at it for the first time, so what is missing is not wrong yet. */
  calm?: boolean | undefined;
  /** How far a run is, by the name of each step. */
  states?: Record<string, StepState>;
  /** With `states`: opens a step of the run. */
  onOpen?: (step: string) => void;
};

export function Canvas(p: Props) {
  const { definition: d } = p;
  const steps = d.steps ?? [];
  // Where nothing is there yet, what starts it is the first question.
  const [selected, setSelected] = useState<Selected>(() => (p.onChange && !d.on?.length && steps.length === 0 ? { part: "start" } : undefined));
  const past = useRef<{ back: WorkflowDefinition[]; again: WorkflowDefinition[]; at: number }>({ back: [], again: [], at: 0 });
  const agents = new Map((useRead("agents.list", {}).data?.items ?? []).map((a) => [a.member.id, a.member.name]));
  const chosen = selected?.part === "step" ? steps.find((s) => s.id === selected.id) : undefined;

  const set = (next: WorkflowDefinition, merge = false) => {
    const h = past.current;
    // Typing in one field is undone at once, not letter by letter.
    const now = performance.now();
    if (!merge || now - h.at > 1200 || h.again.length > 0) h.back = [...h.back.slice(-99), d];
    h.at = merge ? now : 0;
    h.again = [];
    p.onChange?.(next);
  };
  const go = (from: "back" | "again", to: "back" | "again") => {
    const next = past.current[from].at(-1);
    if (!next) return;
    past.current = { ...past.current, [from]: past.current[from].slice(0, -1), [to]: [...past.current[to], d], at: 0 };
    p.onChange?.(next);
  };
  const add = (id: string, name: string, begun: Partial<Step>, where: (step: Step) => Step[]) => {
    const free = freeId(steps, id);
    const n = free.slice(id.length + 1);
    // Called what it is, until someone calls it something else.
    const step = { id: free, name: n ? `${name} ${n}` : name, ...begun } as Step;
    set({ ...d, steps: where(step) });
    setSelected({ part: "step", id: step.id });
  };
  const about = (d.on ?? []).some((x) => x.event && x.event !== "connection.received");
  const choices = (where: (step: Step) => Step[]) => {
    const all = (Object.keys(kinds) as StepKind[])
      // It is the only step of its workflow.
      .filter((k) => k !== "workbench" || steps.length === 0)
      .map((k) => {
      const Icon = kinds[k].icon;
      const begun = kinds[k].new();
      // An agent is told nothing but its task, so that names what started it from the beginning.
      if (begun.agent && about) begun.agent.task = `${t("Look at {subject}.", { subject: "{{ event.subject }}" })} `;
      return { name: kinds[k].name, note: kinds[k].about, icon: <Icon aria-hidden="true" />, run: () => add(k === "act" ? "do" : k, kinds[k].name, begun, where) };
    });
    all.splice(1, 0, { name: t("Message"), note: t("Tells a channel something"), icon: <MessageSquare aria-hidden="true" />, run: () => add("tell", t("Message"), newMessage(), where) });
    return all;
  };

  const drawing = draw(steps);
  const problemsOf = (at: number) => (p.problems ?? []).filter((x) => x.step === at);
  const starts = p.problems?.filter((x) => x.step == null && x.field.startsWith("on")) ?? [];

  // Drawing a line from one step to another. The panel has the same as boxes to tick.
  const area = useRef<HTMLDivElement>(null);
  const [pulling, setPulling] = useState<{ from: string; x: number; y: number; over?: string | undefined }>();
  const spot = (e: PointerEvent) => {
    const box = area.current?.getBoundingClientRect();
    return { x: e.clientX - (box?.left ?? 0), y: e.clientY - (box?.top ?? 0) };
  };
  const over = (from: string, at: { x: number; y: number }) => {
    const hit = drawing.places.find((q) => at.x >= q.x && at.x <= q.x + size.width && at.y >= q.y && at.y <= q.y + size.height);
    return hit && canWaitFor(steps, hit.id, from) && !steps.find((s) => s.id === hit.id)?.cleanup ? hit.id : undefined;
  };
  const drop = () => {
    if (pulling?.over) {
      const needs = needsOf(steps, steps.findIndex((s) => s.id === pulling.over));
      const has = needs.includes(pulling.from);
      set({ ...d, steps: setNeeds(steps, pulling.over, has ? needs.filter((n) => n !== pulling.from) : [...needs, pulling.from]) });
    }
    setPulling(undefined);
  };
  const handles = (id: string) => ({
    onPointerDown: (e: PointerEvent) => {
      e.preventDefault();
      e.currentTarget.setPointerCapture(e.pointerId);
      setPulling({ from: id, ...spot(e) });
    },
    onPointerMove: (e: PointerEvent) => pulling && setPulling({ from: id, ...spot(e), over: over(id, spot(e)) }),
    onPointerUp: drop,
    onPointerCancel: () => setPulling(undefined),
  });

  // The whole drawing fits when it opens, and the start is in view.
  const view = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const v = view.current;
    if (v) v.scrollLeft = (v.scrollWidth - v.clientWidth) / 2;
  }, [drawing.width]);

  const top = drawing.lines.find((l) => l.from === undefined)?.points[0]?.[0] ?? drawing.width / 2;
  const from = pulling && drawing.places.find((q) => q.id === pulling.from);
  return (
    <div className="builder" data-changes={Boolean(p.onChange)}>
      <div className="builder-stage">
        {p.onChange && (
          <div className="builder-tools">
            <button type="button" className="icon-button" aria-label={t("Undo")} disabled={past.current.back.length === 0} onClick={() => go("back", "again")}>
              <Undo2 aria-hidden="true" />
            </button>
            <button type="button" className="icon-button" aria-label={t("Do it again")} disabled={past.current.again.length === 0} onClick={() => go("again", "back")}>
              <Redo2 aria-hidden="true" />
            </button>
          </div>
        )}
        <div className="builder-view" ref={view}>
        <div className="drawing" dir="ltr" ref={area} role="group" aria-label={t("Steps of {name}", { name: d.name || t("this workflow") })} style={{ inlineSize: drawing.width, blockSize: drawing.height + (p.onChange ? 36 : 0) }}>
          <svg width={drawing.width} height={drawing.height} aria-hidden="true">
            {drawing.lines.map((l) => (
              <path key={`${l.from} ${l.to}`} d={pathOf(l.points)} data-near={chosen !== undefined && (l.from === chosen.id || l.to === chosen.id)} data-state={p.states?.[l.to]} />
            ))}
            {pulling && from && <path className="pulling" d={pathOf([[from.x + size.width / 2, from.y + size.height], [pulling.x, Math.max(pulling.y, from.y + size.height + 1)]])} />}
          </svg>
          <div className="node start" style={{ left: top - size.width / 2, top: 0, width: size.width, height: size.height }}>
            <button type="button" className="node-open" aria-pressed={selected?.part === "start"} onClick={() => setSelected({ part: "start" })}>
              <CalendarClock aria-hidden="true" />
              <span>
                <strong>{t("Starts with")}</strong>
                <span className="small muted" dir="auto">{(d.on ?? []).length > 1 ? t("{first}, or {n} more", { first: sayTrigger((d.on ?? [])[0] as WorkflowTrigger), n: (d.on ?? []).length - 1 }) : sayTrigger((d.on ?? [])[0] ?? {})}</span>
              </span>
            </button>
            {starts.length > 0 && <Wrong n={starts.length} calm={p.calm} />}
          </div>
          {p.onChange && (
            <div className="node-add" style={{ left: top, top: size.height }}>
              <Menu label={t("Add a step at the start")} className="agents-add" button={<Named icon={Plus} name={t("Add a step at the start")} />} choices={choices((s) => insertAfter(steps, undefined, s))} />
            </div>
          )}
          {steps.map((s, i) => {
            const at = drawing.places.find((q) => q.id === s.id);
            if (!at) return null;
            const k = kinds[kindOf(s)];
            const Icon = isMessage(s) ? MessageSquare : k.icon;
            const wrong = problemsOf(i);
            const needs = needsOf(steps, i);
            const title = s.name || s.id;
            const state = p.states?.[s.id];
            return (
              <div key={s.id} className="node" data-kind={kindOf(s)} data-target={pulling?.over === s.id} data-aside={Boolean(s.cleanup || (s.after && s.after !== "success"))} style={{ left: at.x, top: at.y, width: size.width, height: size.height }}>
                <button
                  type="button"
                  className="node-open"
                  aria-pressed={chosen?.id === s.id}
                  onClick={() => {
                    if (p.onOpen) p.onOpen(s.id);
                    else setSelected({ part: "step", id: s.id });
                  }}
                >
                  <Icon aria-hidden="true" />
                  <span>
                    <strong dir="auto">{title}</strong>
                    <span className="small muted" dir="auto">
                      {sayStep(s, agents, steps)}
                    </span>
                    <span className="unseen">
                      {k.name}. {s.cleanup ? t("Runs when everything else has ended.") : needs.length ? t("Comes after {steps}.", { steps: needs.map((id) => steps.find((x) => x.id === id)?.name || id).join(", ") }) : t("Starts at once.")}
                    </span>
                  </span>
                </button>
                {state && (
                  <span className="node-state">
                    <StepMark state={state} />
                  </span>
                )}
                {s.cleanup || (s.after && s.after !== "success") ? null : answersFor(s, steps).length > 0 && <span className="node-when small" dir="auto">{t("if the answer is {answer}", { answer: list(answersFor(s, steps)) })}</span>}
                {(s.cleanup || (s.after && s.after !== "success")) && <span className="node-when small">{s.cleanup ? t("at the end, always") : s.after === "failure" ? t("if that fails") : t("however that ends")}</span>}
                {wrong.length > 0 && <Wrong n={wrong.length} calm={p.calm} />}
                {p.onChange && !s.cleanup && (
                  <>
                    <div className="node-add" style={{ left: size.width / 2, top: size.height }}>
                      <Menu className="agents-add" button={<Named icon={Plus} name={t("Add a step after {step}", { step: title })} />} label={t("Add a step after {step}", { step: title })} choices={choices((x) => insertAfter(steps, s.id, x))} />
                    </div>
                    <span className="node-pull" title={t("Pull a line to another step")} aria-hidden="true" {...handles(s.id)} />
                  </>
                )}
              </div>
            );
          })}
        </div>
        </div>
      </div>
      {p.onChange && (
        <Inspector
          whole={p.whole}
          calm={p.calm}
          place={p.place}
          definition={d}
          problems={p.problems ?? []}
          selected={selected?.part === "step" && !chosen ? undefined : selected}
          onSelect={setSelected}
          onChange={(next) => set(next, true)}
          beside={
            chosen && !chosen.cleanup ? (
              <Menu label={t("Add a step beside it")} button={t("Add a step beside it")} choices={choices((x) => insertBeside(steps, chosen.id, x))} />
            ) : undefined
          }
          onStep={(next) => chosen && set({ ...d, steps: change(steps, chosen.id, next) }, true)}
          onRemove={() => {
            if (!chosen) return;
            set({ ...d, steps: remove(steps, chosen.id) });
            setSelected(undefined);
          }}
        />
      )}
    </div>
  );
}

function Named(p: { icon: LucideIcon; name: string }) {
  return (
    <>
      <p.icon aria-hidden="true" />
      <span className="unseen">{p.name}</span>
    </>
  );
}
const Wrong = (p: { n: number; calm: boolean | undefined }) => (
  <span className="node-wrong">
    <StatusMark mark={p.calm ? "empty" : "warn"} tone={p.calm ? "wait" : "bad"}>
      {p.calm ? t("Not finished") : plural(p.n, { one: "{n} mistake", other: "{n} mistakes" })}
    </StatusMark>
  </span>
);
