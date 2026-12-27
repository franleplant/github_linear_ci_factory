// The conditions that a choice of what starts a workflow writes, and how a text that says the same
// is read back as that choice. Few can write a condition.
import type { WorkflowTrigger } from "../../api/ops.gen";

export type Shape = {
  event: string;
  /** What always has to hold. */
  when?: string;
  /** The condition with a value in it, up to and after the value. */
  value?: [string, string];
};

/** The one that asks for the most comes before another of the same event. */
export const shapes = {
  label: { event: "ticket.labelled", value: ["", " in event.about.new_labels"] },
  created: { event: "ticket.created" },
  status: { event: "ticket.moved", value: ["event.data.to == ", ""] },
  given: { event: "ticket.assigned", value: ["event.data.member == ", ""] },
  pull: { event: "pull.created" },
  merged: { event: "pull.merged" },
  "main-fails": { event: "check.finished", when: "event.data.passed == false && event.about.on_default_branch" },
  "check-fails": { event: "check.finished", when: "event.data.passed == false" },
  said: { event: "message.posted", when: "event.data.automatic == false" },
} satisfies Record<string, Shape>;
export type MomentId = keyof typeof shapes;

/** So that work by agents and workflows does not start it. */
export const BY_PERSON = "event.by == 'person'";

export type Read = { id: MomentId; value: string; byPerson: boolean; rest: string };

/** The parts of a condition that all have to hold, or the whole of it where that is not certain. */
export const parts = (when: string): string[] => (/\|\||\(/.test(when) ? [when.trim()] : when.split("&&").map((x) => x.trim())).filter(Boolean);
const quote = (s: string) => `'${s.replaceAll("'", "")}'`;

/** Which of these a trigger is, with what else its condition asks for. */
export function readMoment(x: WorkflowTrigger): Read | undefined {
  const all = parts(x.when ?? "");
  for (const [id, shape] of Object.entries(shapes) as [MomentId, Shape][]) {
    const own = parts(shape.when ?? "");
    if (shape.event !== x.event || !own.every((p) => all.includes(p))) continue;
    let value = "";
    const rest = all.filter((p) => {
      if (own.includes(p) || p === BY_PERSON) return false;
      const [before, after] = shape.value ?? [];
      if (value || before === undefined || after === undefined || !p.startsWith(`${before}'`) || !p.endsWith(`'${after}`)) return true;
      const inside = p.slice(before.length + 1, p.length - after.length - 1);
      if (!inside || inside.includes("'")) return true;
      value = inside;
      return false;
    });
    return { id, value, byPerson: all.includes(BY_PERSON), rest: rest.join(" && ") };
  }
  return undefined;
}
export function writeMoment(x: WorkflowTrigger, to: Partial<Read> & { id: MomentId }): WorkflowTrigger {
  const { id, value = "", byPerson = false, rest = "" } = to;
  const shape: Shape = shapes[id];
  const all = [...parts(shape.when ?? ""), ...(value && shape.value ? [`${shape.value[0]}${quote(value)}${shape.value[1]}`] : []), ...(byPerson ? [BY_PERSON] : []), ...(rest.trim() ? [rest] : [])];
  return { ...x, event: shape.event, when: all.length ? all.join(" && ") : null };
}

/** Of a condition that did not hold, which choice it was, what it asked for and what was there instead. */
export function readWhy(why: string): { id: MomentId; wanted: string; found: string[] } | undefined {
  for (const [id, shape] of Object.entries(shapes) as [MomentId, Shape][]) {
    const [before, after] = shape.value ?? [];
    if (before === undefined || after === undefined || !why.startsWith(`${before}'`)) continue;
    const at = why.indexOf(`'${after} does not hold: `);
    if (at < 0) continue;
    try {
      const found: unknown = JSON.parse(why.slice(why.indexOf(" is ", at) + 4));
      return { id, wanted: why.slice(before.length + 1, at), found: [found].flat().map(String) };
    } catch {
      return undefined;
    }
  }
  return undefined;
}
