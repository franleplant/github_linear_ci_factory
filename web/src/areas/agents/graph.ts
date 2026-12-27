// A workflow's steps as a graph: what comes after what, where each is drawn, and how a change to
// the drawing changes the steps. Nothing here shows anything, so `web/check` can test it.
import type { Scope, StepKind, WorkflowDefinition, WorkflowStep } from "../../api/ops.gen";
import { goesOn, readAnswer, reworded, under, writeAnswer } from "./answers.ts";

export type Step = WorkflowStep;
type Known = { step: Step; needs: string[] };

/** What a step waits for. Left out, it is the step before it. */
export function needsOf(steps: Step[], at: number): string[] {
  const step = steps[at];
  if (!step) return [];
  if (step.needs) return step.needs;
  if (step.cleanup) return [];
  const before = steps.slice(0, at).findLast((s) => !s.cleanup);
  return before ? [before.id] : [];
}
const known = (steps: Step[]): Known[] => steps.map((step, at) => ({ step, needs: needsOf(steps, at) }));
const same = (a: string[], b: string[]) => a.length === b.length && a.every((x) => b.includes(x));

/** Each step after everything it waits for, and otherwise in the order they were. */
function ordered(all: Known[]): Known[] {
  const out: Known[] = [];
  let left = all;
  while (left.length > 0) {
    // In a circle there is no order, and the check of the workflow says so.
    const next = left.find((k) => !left.some((o) => k.needs.includes(o.step.id) && o !== k)) ?? (left[0] as Known);
    out.push(next);
    left = left.filter((k) => k !== next);
  }
  return out;
}
/** Writes down only what does not go without saying, so that a simple list of steps stays one. */
function settled(all: Known[]): Step[] {
  const steps = ordered(all).map(({ step, needs }) => ({ step, needs }));
  const out: Step[] = [];
  for (const { step, needs } of steps) {
    const { needs: said, ...rest } = step;
    const plain = [...out, rest as Step];
    const goes = same(needsOf(plain, out.length), needs);
    out.push(goes && !said ? (rest as Step) : { ...rest, needs: said && same(said, needs) ? said : needs });
  }
  return out;
}

export function kindOf(s: Step): StepKind {
  if (s.deploy) return "deploy";
  if (s.preview) return "preview";
  if (s.workbench) return "workbench";
  // What a shared step does is only known where it is kept.
  if (s.run != null || s.uses) return "command";
  if (s.agent) return "agent";
  if (s.ask) return "ask";
  if (s.act) return "act";
  if (s.call) return "call";
  return s.workflow ? "workflow" : "wait";
}

export function freeId(steps: Step[], wanted: string): string {
  const base = wanted.toLowerCase().normalize("NFKD").replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "").slice(0, 40) || "step";
  let id = base;
  for (let n = 2; steps.some((s) => s.id === id); n++) id = `${base}-${n}`;
  return id;
}

/** Puts a step on the lines that leave `after`, or at the start. What waited for `after` waits for the new one. */
export function insertAfter(steps: Step[], after: string | undefined, step: Step): Step[] {
  const all = known(steps);
  const at = after === undefined ? 0 : all.findIndex((k) => k.step.id === after) + 1;
  const moved = all.map((k) => {
    if (k.step.cleanup) return k;
    // A question that comes between decides whether what follows it happens.
    const next = (needs: string[]) => ({ step: under(k.step, step.id, goesOn(step)), needs });
    if (after === undefined) return k.needs.length === 0 ? next([step.id]) : k;
    return k.needs.includes(after) ? next(k.needs.map((n) => (n === after ? step.id : n))) : k;
  });
  const asks = all.find((k) => k.step.id === after)?.step;
  const put = asks ? under(step, asks.id, goesOn(asks)) : step;
  return settled([...moved.slice(0, at), { step: put, needs: after === undefined ? [] : [after] }, ...moved.slice(at)]);
}
/** Adds a step that starts when `beside` does. */
export function insertBeside(steps: Step[], beside: string, step: Step): Step[] {
  const all = known(steps);
  const at = all.findIndex((k) => k.step.id === beside);
  // Beside what follows one answer stands what follows another.
  let put = step;
  for (const asks of all.filter((k) => k.step.ask && all[at]?.needs.includes(k.step.id)).map((k) => k.step)) {
    const taken = all.filter((k) => k.needs.includes(asks.id)).map((k) => readAnswer(k.step.when, asks.id).answer);
    put = under(put, asks.id, asks.ask?.options.find((o) => !taken.includes(o)) ?? readAnswer(all[at]?.step.when, asks.id).answer);
  }
  return settled([...all.slice(0, at + 1), { step: put, needs: all[at]?.needs ?? [] }, ...all.slice(at + 1)]);
}
/** What waited for a removed step waits for what that one waited for. */
export function remove(steps: Step[], id: string): Step[] {
  const all = known(steps);
  const gone = all.find((k) => k.step.id === id);
  if (!gone) return steps;
  const left = all.filter((k) => k !== gone);
  const without = (needs: string[]) => [...new Set(needs.flatMap((n) => (n === id ? gone.needs : [n])))];
  // Nobody can answer a question that is gone.
  const free = (s: Step): Step => (gone.step.ask && readAnswer(s.when, id).answer !== undefined ? { ...s, when: writeAnswer(s.when, id, undefined) } : s);
  return settled(left.map((k) => ({ needs: without(k.needs), step: free(k.step.take?.includes(id) ? { ...k.step, take: k.step.take.filter((x) => x !== id) } : k.step) })));
}
/** Everything that has to end before a step can start, directly or not. */
export function before(steps: Step[], id: string): Set<string> {
  const all = new Map(known(steps).map((k) => [k.step.id, k.needs]));
  const found = new Set<string>();
  const look = [...(all.get(id) ?? [])];
  for (let n = look.pop(); n !== undefined; n = look.pop()) {
    if (found.has(n)) continue;
    found.add(n);
    look.push(...(all.get(n) ?? []));
  }
  return found;
}
/** Whether `id` could wait for `on` without a circle. */
export const canWaitFor = (steps: Step[], id: string, on: string): boolean => id !== on && !before(steps, on).has(id);
export function setNeeds(steps: Step[], id: string, needs: string[]): Step[] {
  return settled(known(steps).map((k) => (k.step.id === id ? { ...k, needs } : k)));
}
export function change(steps: Step[], id: string, to: Step): Step[] {
  // Cleanup starts when everything else has ended, and nothing waits for it by itself.
  const was = steps.find((s) => s.id === id);
  if (was && Boolean(was.cleanup) !== Boolean(to.cleanup)) {
    const left = remove(steps, id);
    const last = known(left).filter((k) => !k.step.cleanup);
    const ends = last.filter((k) => !last.some((o) => o.needs.includes(k.step.id))).map((k) => k.step.id);
    const { needs: _, ...rest } = to;
    return settled([...known(left), { step: rest as Step, needs: to.cleanup ? [] : ends }]);
  }
  const next = steps.map((s) => (s.id === id ? to : s));
  return was ? reworded(next, was, to) : next;
}

/** Gives a step another short name, wherever it is used. */
export function rename(d: WorkflowDefinition, id: string, to: string): WorkflowDefinition {
  const used = new RegExp(`\\bsteps\\.${id.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}(?![\\w-])`, "g");
  const inside = <T>(v: T): T => {
    if (typeof v === "string") return v.replace(used, `steps.${to}`) as T;
    if (Array.isArray(v)) return v.map(inside) as T;
    if (v && typeof v === "object") return Object.fromEntries(Object.entries(v).map(([k, x]) => [k, inside(x)])) as T;
    return v;
  };
  const swap = (all: string[]) => all.map((x) => (x === id ? to : x));
  const steps = (d.steps ?? []).map((s) => {
    const step = inside(s);
    return { ...step, id: s.id === id ? to : s.id, ...(s.needs ? { needs: swap(s.needs) } : {}), ...(s.take ? { take: swap(s.take) } : {}) };
  });
  return { ...d, ...(d.outputs ? { outputs: inside(d.outputs) } : {}), steps };
}

export type Place = { id: string; x: number; y: number };
export type Line = { from: string | undefined; to: string; points: [number, number][] };
export type Drawing = { width: number; height: number; places: Place[]; lines: Line[] };
export const size = { width: 236, height: 62, across: 28, down: 54, pass: 20 };

/**
 * Steps in rows, each below everything it waits for. A line that passes a row has a place of its
 * own there, so that it never runs behind a step. The place of the start is `undefined`'s: the top.
 */
export function draw(steps: Step[]): Drawing {
  const all = known(steps).map((k) => ({ ...k, needs: k.needs.filter((n) => steps.some((s) => s.id === n)) }));
  const rows = new Map<string, number>();
  for (const k of ordered(all)) if (!k.step.cleanup) rows.set(k.step.id, Math.max(0, ...k.needs.map((n) => (rows.get(n) ?? 0) + 1)));
  const last = Math.max(-1, ...rows.values());
  for (const k of all) if (k.step.cleanup) rows.set(k.step.id, last + 1);

  type Slot = { key: string; from: string[]; wide: number };
  const slots: Slot[][] = Array.from({ length: Math.max(0, ...rows.values()) + 1 }, () => []);
  for (const { step, needs } of all) {
    const row = rows.get(step.id) ?? 0;
    const from = needs.map((n) => {
      let above = n;
      for (let r = (rows.get(n) ?? 0) + 1; r < row; r++) {
        const key = `${n} > ${step.id} @ ${r}`;
        slots[r]?.push({ key, from: [above], wide: size.pass });
        above = key;
      }
      return above;
    });
    slots[row]?.push({ key: step.id, from, wide: size.width });
  }
  const middle = new Map<string, number>();
  let width = size.width;
  for (const row of slots) {
    // Below what they wait for, on average. Those that wait for nothing keep their order.
    const wish = (s: Slot) => (s.from.length ? s.from.reduce((n, f) => n + (middle.get(f) ?? 0), 0) / s.from.length : 0);
    const sorted = row.map((s, n) => ({ s, n, w: wish(s) })).sort((a, b) => a.w - b.w || a.n - b.n);
    const total = row.reduce((n, s) => n + s.wide, 0) + size.across * Math.max(0, row.length - 1);
    // One alone goes straight below. Several are centered on where they would like to be.
    const center = sorted.length ? sorted.reduce((n, x) => n + x.w, 0) / sorted.length : 0;
    let x = center - total / 2;
    for (const { s } of sorted) {
      middle.set(s.key, x + s.wide / 2);
      x += s.wide + size.across;
    }
    width = Math.max(width, total);
  }
  const edges = slots.flat().map((s) => [(middle.get(s.key) ?? 0) - s.wide / 2, (middle.get(s.key) ?? 0) + s.wide / 2] as const);
  const left = Math.min(-size.width / 2, ...edges.map((e) => e[0]));
  const right = Math.max(size.width / 2, ...edges.map((e) => e[1]));
  const top = (row: number) => (row + 1) * (size.height + size.down);
  const at = (key: string) => (middle.get(key) ?? 0) - left;
  const lines: Line[] = [];
  for (const { step, needs } of all) {
    const row = rows.get(step.id) ?? 0;
    const end: [number, number] = [at(step.id), top(row)];
    if (needs.length === 0 && !step.cleanup) lines.push({ from: undefined, to: step.id, points: [[-left, size.height], end] });
    for (const n of needs) {
      const r0 = rows.get(n) ?? 0;
      const points: [number, number][] = [[at(n), top(r0) + size.height]];
      for (let r = r0 + 1; r < row; r++) {
        const x = at(`${n} > ${step.id} @ ${r}`);
        points.push([x, top(r)], [x, top(r) + size.height]);
      }
      lines.push({ from: n, to: step.id, points: [...points, end] });
    }
  }
  const places = all.map(({ step }) => ({ id: step.id, x: at(step.id) - size.width / 2, y: top(rows.get(step.id) ?? 0) }));
  return { width: right - left, height: steps.length ? top(slots.length - 1) + size.height : size.height, places, lines };
}
/** Down, with a soft bend where a line changes column. */
export function pathOf(points: [number, number][]): string {
  return points
    .map(([x, y], i) => {
      const from = points[i - 1];
      if (!from) return `M${x} ${y}`;
      const half = (y - from[1]) / 2;
      return from[0] === x ? `L${x} ${y}` : `C${from[0]} ${from[1] + half} ${x} ${y - half} ${x} ${y}`;
    })
    .join("");
}

/** Lets a workflow change this place, instead of another that nothing in it names any more. */
export function allow(d: WorkflowDefinition, place: string, level: "read" | "write" = "write", instead?: string): WorkflowDefinition {
  const may = d.may ?? {};
  const left = (may[level] ?? []).filter((x) => x !== instead || JSON.stringify([d.steps, d.on]).includes(`"${x}"`));
  return { ...d, may: { ...may, [level]: left.includes(place as Scope) ? left : [...left, place as Scope] } };
}
