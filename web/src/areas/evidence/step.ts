// Keeps two recordings of the same steps together (EV-14).
import type { EvidenceRecording } from "../../api/ops.gen";

/** One stretch between captions that both have. The side that is done sooner waits for the other. */
export type Stretch = { text: string; start: number; length: number; before: { from: number; length: number }; after: { from: number; length: number } };

const captions = (r: EvidenceRecording | undefined) => [...(r?.captions ?? [])].sort((a, b) => a.at - b.at);

/**
 * Lines up two recordings by the captions they share, in order. Without any, they only start
 * together. Either may be missing.
 */
export function together(before: EvidenceRecording | undefined, after: EvidenceRecording | undefined, lengths: { before: number; after: number }): Stretch[] {
  const [a, b] = [captions(before), captions(after)];
  const marks = [{ text: "", before: 0, after: 0 }];
  let from = 0;
  for (const c of a) {
    const found = b.findIndex((x, i) => i >= from && x.text === c.text);
    if (found < 0) continue;
    from = found + 1;
    marks.push({ text: c.text, before: Math.min(c.at, lengths.before), after: Math.min(b[found]?.at ?? 0, lengths.after) });
  }
  let start = 0;
  return marks.flatMap((m, i) => {
    const next = marks[i + 1] ?? { before: lengths.before, after: lengths.after };
    const one = { from: m.before, length: Math.max(0, next.before - m.before) };
    const other = { from: m.after, length: Math.max(0, next.after - m.after) };
    const length = Math.max(one.length, other.length);
    const stretch = { text: m.text, start, length, before: one, after: other };
    start += length;
    return length > 0 ? [stretch] : [];
  });
}

export const total = (s: Stretch[]): number => s.reduce((n, x) => n + x.length, 0);

/** Where one side is at a moment of both, and whether it waits there. */
export function place(stretches: Stretch[], side: "before" | "after", at: number): { at: number; waits: boolean } {
  const s = stretches.findLast((x) => x.start <= at) ?? stretches[0];
  if (!s) return { at: 0, waits: true };
  const own = s[side];
  const into = at - s.start;
  return { at: own.from + Math.min(into, own.length), waits: into >= own.length };
}
/** The moment of both at which one side is at a time of its own. */
export function momentOf(stretches: Stretch[], side: "before" | "after", at: number): number {
  const s = stretches.findLast((x) => x[side].from <= at && x[side].length > 0) ?? stretches[0];
  return s ? s.start + Math.min(at - s[side].from, s[side].length) : 0;
}
