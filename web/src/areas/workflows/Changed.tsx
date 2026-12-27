// What differs between two versions of a workflow, in words. Few who change one read its text.
import { type ReactNode } from "react";
import type { Scope, WorkflowDefinition, WorkflowPermissions, WorkflowStep } from "../../api/ops.gen";
import { list, number, rich, t } from "../../text";
import { PlaceName } from "./common";
import { useNames } from "../../ui";
import { readAnswer } from "../agents/answers";
import { sayTrigger } from "../agents/moments";
import { needsOf } from "../agents/graph";

/** One difference: what it is about, and the words before and after where they are short enough to read. */
type Difference = { key: string; what: ReactNode; from?: string | undefined; to?: string | undefined };

const same = (a: unknown, b: unknown) => JSON.stringify(a ?? null) === JSON.stringify(b ?? null);
const nameOf = (s: WorkflowStep) => s.name || s.id;
const nothing = t("nothing");

/** What people choose in a step, in the order of the form. The rest is said as one. */
const said: { of: string; name: string; read: (s: WorkflowStep) => unknown; say?: (s: WorkflowStep, names: (id: string) => string) => string }[] = [
  { of: "name", name: t("its name"), read: (s) => s.name, say: nameOf },
  { of: "agent.agent", name: t("who does it"), read: (s) => s.agent?.agent, say: (s, names) => names(s.agent?.agent ?? "") },
  { of: "agent.task", name: t("the task"), read: (s) => s.agent?.task },
  { of: "ask.question", name: t("the question"), read: (s) => s.ask?.question },
  { of: "ask.options", name: t("the answers"), read: (s) => s.ask?.options, say: (s) => (s.ask?.options ?? []).join(" / ") },
  { of: "ask.recommend", name: t("what is recommended"), read: (s) => s.ask?.recommend },
  { of: "ask.hours", name: t("how many hours it waits"), read: (s) => s.ask?.hours },
  { of: "act.input", name: t("what it does"), read: (s) => s.act, say: (s) => String((s.act?.input as { text?: string } | undefined)?.text ?? s.act?.op ?? "") },
  { of: "run", name: t("the command"), read: (s) => s.run },
  { of: "when", name: t("when it runs"), read: (s) => [s.when, s.after, s.cleanup] },
];
const parts = new Set(["id", "needs", "name", "agent", "ask", "act", "run", "when", "after", "cleanup"]);

function ofSteps(before: WorkflowDefinition, now: WorkflowDefinition, names: (id: string) => string): Difference[] {
  const [old, next] = [before.steps ?? [], now.steps ?? []];
  const under = (s: WorkflowStep, all: WorkflowStep[]) => {
    const answers = all.flatMap((q) => (q.ask ? (readAnswer(s.when, q.id).answer ?? []) : []));
    if (s.cleanup) return t("at the end, always");
    if (answers.length) return t("if the answer is {answer}", { answer: list(answers) });
    return s.when ? t("only if {condition}", { condition: s.when }) : t("every time");
  };
  const out: Difference[] = [];
  for (const s of old) if (!next.some((n) => n.id === s.id)) out.push({ key: `- ${s.id}`, what: rich("The step {step} is gone", { step: <bdi>{nameOf(s)}</bdi> }) });
  next.forEach((s, at) => {
    const was = old.find((o) => o.id === s.id);
    const step = <bdi>{nameOf(s)}</bdi>;
    if (!was) return void out.push({ key: `+ ${s.id}`, what: rich("The step {step} is new", { step }) });
    for (const f of said) {
      if (same(f.read(was), f.read(s))) continue;
      const word = (x: WorkflowStep, all: WorkflowStep[]) => (f.of === "when" ? under(x, all) : f.say ? f.say(x, names) : String(f.read(x) ?? "")) || nothing;
      out.push({ key: `${f.of} ${s.id}`, what: rich("{step}, {what}", { step, what: f.name }), from: word(was, old), to: word(s, next) });
    }
    const waits = (all: WorkflowStep[], i: number) => list(needsOf(all, i).map((id) => nameOf(all.find((x) => x.id === id) ?? ({ id } as WorkflowStep)))) || t("the start");
    const inserted = needsOf(next, at).some((id) => !old.some((o) => o.id === id)) || needsOf(old, old.indexOf(was)).some((id) => !next.some((n) => n.id === id));
    // A step that came or went before it says so already.
    if (!inserted && !same(needsOf(old, old.indexOf(was)).toSorted(), needsOf(next, at).toSorted())) out.push({ key: `needs ${s.id}`, what: rich("{step}, {what}", { step, what: t("what it comes after") }), from: waits(old, old.indexOf(was)), to: waits(next, at) });
    const rest = (x: WorkflowStep) => Object.fromEntries(Object.entries(x).filter(([k]) => !parts.has(k)).sort(([a], [b]) => a.localeCompare(b)));
    const others = (x: WorkflowStep) => [rest(x), { ...x.agent, agent: null, task: null }, { ...x.ask, question: null, options: null, recommend: null, hours: null }];
    if (!same(others(was), others(s))) out.push({ key: `rest ${s.id}`, what: rich("{step}, {what}", { step, what: t("its other settings") }) });
  });
  return out;
}

function ofAccess(before: WorkflowPermissions | undefined, now: WorkflowPermissions | undefined): Difference[] {
  const out: Difference[] = [];
  for (const level of ["write", "read"] as const) {
    const [old, next] = [before?.[level] ?? [], now?.[level] ?? []];
    const place = (p: string) => <PlaceName scope={p as Scope} />;
    for (const p of next.filter((x) => !old.includes(x))) out.push({ key: `may ${level} ${p}`, what: level === "write" ? rich("It may now change things in {place}", { place: place(p) }) : rich("It may now read {place}", { place: place(p) }) });
    for (const p of old.filter((x) => !next.includes(x))) out.push({ key: `not ${level} ${p}`, what: level === "write" ? rich("It may no longer change things in {place}", { place: place(p) }) : rich("It may no longer read {place}", { place: place(p) }) });
  }
  const rest = (m: WorkflowPermissions | undefined) => ({ ...m, read: null, write: null });
  if (!same(rest(before), rest(now))) out.push({ key: "may", what: t("What else it may do") });
  return out;
}

function differences(before: WorkflowDefinition, now: WorkflowDefinition, names: (id: string) => string): Difference[] {
  const starts = (d: WorkflowDefinition) => list((d.on ?? []).map(sayTrigger)) || nothing;
  const out: Difference[] = [];
  if (before.name !== now.name) out.push({ key: "name", what: t("Its name"), from: before.name, to: now.name });
  if (!same(before.about, now.about)) out.push({ key: "about", what: t("What it is for"), from: before.about || nothing, to: now.about || nothing });
  if (!same([before.on, before.when], [now.on, now.when])) {
    const [from, to] = [starts(before), starts(now)];
    out.push({ key: "on", what: t("What starts it"), ...(from === to ? {} : { from, to }) });
  }
  out.push(...ofSteps(before, now, names), ...ofAccess(before.may, now.may));
  if ((before.limits?.dollars ?? 5) !== (now.limits?.dollars ?? 5)) {
    const money = (d: WorkflowDefinition) => number(d.limits?.dollars ?? 5, { style: "currency", currency: "USD" });
    out.push({ key: "dollars", what: t("What a run can cost at most"), from: money(before), to: money(now) });
  }
  if (!same({ ...before.limits, dollars: null }, { ...now.limits, dollars: null })) out.push({ key: "limits", what: t("Its limits") });
  if (!same(before.inputs, now.inputs)) out.push({ key: "inputs", what: t("What it asks for when started by hand") });
  if (!same([before.help, before.outputs, before.environments, before.subject], [now.help, now.outputs, now.environments, now.subject])) out.push({ key: "rest", what: t("Its other settings") });
  return out;
}

/** What changed from one version to another, each in a line. */
export function Changed(p: { before: WorkflowDefinition; now: WorkflowDefinition }) {
  const names = useNames();
  const all = differences(p.before, p.now, names);
  if (all.length === 0) return <p className="muted">{t("It does the same as before. Only how it is written changed.")}</p>;
  return (
    <ul className="workflows-changed" aria-label={t("What changed")}>
      {all.map((d) => (
        <li key={d.key}>
          <strong>{d.what}</strong>
          {d.to !== undefined && (
            <span className="was-now">
              <del dir="auto">{d.from}</del> <ins dir="auto">{d.to}</ins>
            </span>
          )}
        </li>
      ))}
    </ul>
  );
}
