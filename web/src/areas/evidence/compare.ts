import type { CodeLine } from "../../api/ops.gen";

/** Two texts as one list of lines, where what is the same stands once. */
export function compare(before: string, after: string): CodeLine[] {
  const lines = (s: string) => (s === "" ? [] : s.replace(/\n$/, "").split("\n"));
  const [a, b] = [lines(before), lines(after)];
  // For very long output only its start and end are matched, so that the page stays quick.
  const small = a.length * b.length <= 1_000_000;
  const common = Array.from({ length: a.length + 1 }, () => new Uint32Array(small ? b.length + 1 : 1));
  const at = (i: number, j: number): number => (small ? (common[i]?.[j] ?? 0) : 0);
  if (small)
    for (let i = a.length - 1; i >= 0; i--) {
      const row = common[i];
      if (row) for (let j = b.length - 1; j >= 0; j--) row[j] = a[i] === b[j] ? at(i + 1, j + 1) + 1 : Math.max(at(i + 1, j), at(i, j + 1));
    }
  const out: CodeLine[] = [];
  let [i, j] = [0, 0];
  while (i < a.length || j < b.length) {
    if (i < a.length && j < b.length && a[i] === b[j]) out.push({ before: ++i, after: ++j, text: a[i - 1] ?? "" });
    else if (i < a.length && (j >= b.length || at(i + 1, j) >= at(i, j + 1))) out.push({ before: ++i, text: a[i - 1] ?? "" });
    else out.push({ after: ++j, text: b[j - 1] ?? "" });
  }
  return out;
}
