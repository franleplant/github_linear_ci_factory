// What a step does with the answer to a question before it. It is written as a condition, such as
// `steps.agree.output.answer == 'Yes'`, which few people can write, so it is chosen in words.
import type { WorkflowStep as Step } from "../../api/ops.gen";
import { parts } from "./conditions.ts";

const place = (id: string) => `steps.${id}.output.answer == `;
const quoted = (s: string) => (s.includes("'") ? `"${s}"` : `'${s}'`);
const inside = (p: string) => /^'([^']*)'$|^"([^"]*)"$/.exec(p)?.slice(1).find((x) => x !== undefined);

/** Under which answer to a question a step runs, and what else its condition asks for. */
export function readAnswer(when: string | null | undefined, question: string): { answer: string | undefined; rest: string } {
  const all = parts(when ?? "");
  const at = all.findIndex((p) => p.startsWith(place(question)) && inside(p.slice(place(question).length)) !== undefined);
  return { answer: inside(all[at]?.slice(place(question).length) ?? ""), rest: all.filter((_, i) => i !== at).join(" && ") };
}
export function writeAnswer(when: string | null | undefined, question: string, answer: string | undefined): string | null {
  const { rest } = readAnswer(when, question);
  return [...(answer === undefined ? [] : [place(question) + quoted(answer)]), ...(rest ? [rest] : [])].join(" && ") || null;
}
const reads = (s: Step, question: string): boolean => (s.when ?? "").includes(`steps.${question}.output`);
/** The step runs only under this answer, unless it says something about the answer already. */
export const under = (s: Step, question: string, answer: string | undefined): Step => (answer === undefined || s.cleanup || reads(s, question) ? s : { ...s, when: writeAnswer(s.when, question, answer) });

/** The answer that lets the work go on: what is recommended, or the first. */
export const goesOn = (s: Step | undefined): string | undefined => s?.ask?.recommend ?? s?.ask?.options[0];

/** A question whose answers were written anew. What names the old wording of one names the new one. */
export function reworded(steps: Step[], was: Step, now: Step): Step[] {
  if (!was.ask || !now.ask || was.ask.options.join("\n") === now.ask.options.join("\n")) return steps;
  const { ask } = now;
  const lost = new Set([...steps.map((s) => readAnswer(s.when, now.id).answer), ask.recommend ?? undefined].filter((a): a is string => a !== undefined && !ask.options.includes(a)));
  const fresh = ask.options.filter((o) => !was.ask?.options.includes(o));
  const [old, to] = [[...lost][0], fresh[0]];
  if (lost.size !== 1 || fresh.length !== 1 || old === undefined || to === undefined) return steps;
  return steps.map((s) => {
    if (s.id === now.id) return s.ask?.recommend === old ? { ...s, ask: { ...s.ask, recommend: to } } : s;
    return readAnswer(s.when, now.id).answer === old ? { ...s, when: writeAnswer(s.when, now.id, to) } : s;
  });
}
