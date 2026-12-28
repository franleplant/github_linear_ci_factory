// The places where two versions of a text differ, each with the lines around it and the edit that
// takes only that one back (PLAN-11).
import type { Put, Stretch } from "../../api/ops.gen.ts";

export type Hunk = {
  /** The heading it is under. */
  under: string;
  /** The lines that differ, with what was written and what was taken out in them. */
  parts: Stretch[];
  /** Takes back what is different here. Places are counted in the later text. */
  back: Put[];
};
const lengthOf = (text: string): number => [...text].length;

/** `runs` are what `documents.compare` answers, up to the text as it is now. */
export function hunksOf(runs: Stretch[]): Hunk[] {
  type Line = { parts: Stretch[]; back: Put[]; changed: boolean; blank: boolean };
  const lines: Line[] = [];
  let line: Line = { parts: [], back: [], changed: false, blank: true };
  let at = 0;
  for (const r of runs) {
    for (const [n, text] of r.text.split("\n").entries()) {
      if (n > 0) {
        const last = line;
        // The end of the line belongs to the same run, so it is part of what was written or taken out.
        note(last, "\n", r.fate);
        lines.push(last);
        line = { parts: [], back: [], changed: false, blank: true };
      }
      if (text) note(line, text, r.fate);
    }
  }
  lines.push(line);
  function note(to: Line, text: string, fate: Stretch["fate"]): void {
    if (text.trim()) to.blank = false;
    const size = lengthOf(text);
    const last = to.parts.at(-1);
    if (last?.fate === fate) last.text += text;
    else to.parts.push({ fate, text });
    if (fate !== "same") {
      to.changed = true;
      const before = to.back.at(-1);
      const joins = before && before.at + (before.remove ?? 0) === at;
      const put = joins ? before : { at, remove: 0, insert: "" };
      if (!joins) to.back.push(put);
      if (fate === "added") put.remove = (put.remove ?? 0) + size;
      else put.insert = (put.insert ?? "") + text;
    }
    if (fate !== "removed") at += size;
  }

  const out: Hunk[] = [];
  let under = "";
  let open: Hunk | undefined;
  // Blank lines between two that differ do not part them, and are kept only if another follows.
  let blank: Stretch[] = [];
  for (const l of lines) {
    if (l.changed) {
      if (!open) out.push((open = { under, parts: [], back: [] }));
      open.parts.push(...blank, ...l.parts);
      for (const p of l.back) {
        const before = open.back.at(-1);
        // Two edits at one place are one, or their order could be read two ways.
        if (before && before.at + (before.remove ?? 0) === p.at) {
          before.remove = (before.remove ?? 0) + (p.remove ?? 0);
          before.insert = (before.insert ?? "") + (p.insert ?? "");
        } else open.back.push(p);
      }
      blank = [];
    } else if (open && l.blank && l.parts.length > 0) blank.push(...l.parts);
    else {
      open = undefined;
      blank = [];
    }
    const heading = /^#{1,3}\s+(.+?)\s*#*\s*$/.exec(l.parts.filter((x) => x.fate !== "removed").map((x) => x.text).join(""));
    if (heading) under = heading[1]?.replace(/[*_`]/g, "") ?? "";
  }
  return out;
}
