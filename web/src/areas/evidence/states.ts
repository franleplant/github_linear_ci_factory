// How a failing case unfolds: what every value is after each step.
import type { CaseStep, FailingCase } from "../../api/ops.gen";

/**
 * Splits a value that holds several, as TLA+ writes a function, `(ann :> 0 @@ bo :> 1)`, or a record,
 * `[a |-> 1, b |-> 2]`. Anything else stays as it is.
 */
export function parts(value: string): [key: string, value: string][] | undefined {
  const inner = value.trim();
  const [open, close, between, arrow] = inner.startsWith("(") ? ["(", ")", "@@", ":>"] : ["[", "]", ",", "|->"];
  if (!inner.startsWith(open) || !inner.endsWith(close) || !inner.includes(arrow)) return undefined;
  const pieces: string[] = [];
  let [deep, quoted, from] = [0, false, 1];
  for (let i = 1; i < inner.length - 1; i++) {
    const c = inner[i] ?? "";
    if (c === '"') quoted = !quoted;
    if (quoted) continue;
    if ("([{<".includes(c) && inner.slice(i, i + 2) !== "<=") deep++;
    if (")]}".includes(c) || (c === ">" && inner[i - 1] === ">")) deep--;
    if (deep < 0) return undefined;
    if (deep === 0 && inner.startsWith(between, i)) {
      pieces.push(inner.slice(from, i));
      from = i + between.length;
    }
  }
  pieces.push(inner.slice(from, -1));
  const out: [string, string][] = [];
  for (const piece of pieces) {
    const at = piece.indexOf(arrow);
    if (at < 0) return undefined;
    out.push([piece.slice(0, at).trim(), piece.slice(at + arrow.length).trim()]);
  }
  return out;
}

export type Cell = { name: string; of?: string; value: string; was?: string; changed: boolean };

/** Every value after a step, with those that the step changed marked. */
export function after(c: FailingCase, step: number): Cell[] {
  const now = new Map<string, string>();
  let before = new Map<string, string>();
  c.steps.slice(0, step + 1).forEach((s: CaseStep, n) => {
    if (n === step) before = new Map(now);
    for (const ch of s.changes ?? []) now.set(ch.name, ch.after);
  });
  // A step that says how a value was before knows better than an earlier one that said nothing.
  for (const ch of c.steps[step]?.changes ?? []) if (ch.before != null && !before.has(ch.name)) before.set(ch.name, ch.before);
  const cells: Cell[] = [];
  const add = (name: string, value: string, was: string | undefined, of?: string) =>
    cells.push({ name, value, changed: step > 0 && was !== value, ...(was !== undefined && was !== value ? { was } : {}), ...(of ? { of } : {}) });
  for (const [name, value] of now) {
    const [whole, old] = [parts(value), before.get(name)];
    const oldParts = new Map(old === undefined ? [] : parts(old));
    if (whole) for (const [k, v] of whole) add(k, v, oldParts.get(k), name);
    else add(name, value, old);
  }
  return cells;
}

/** Whose part of the state a step changed, if it is one: the clerk who paid out, or the node that took over. */
export function whose(c: FailingCase, step: number): string | undefined {
  if (step === 0) return undefined;
  const keys = new Set(after(c, step).flatMap((x) => (x.changed && x.of ? [x.name] : [])));
  return keys.size === 1 ? [...keys][0] : undefined;
}
