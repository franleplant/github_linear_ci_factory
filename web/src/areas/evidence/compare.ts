import type { CodeLine } from "../../api/ops.gen";

/**
 * Two texts as one list of lines, where what is the same stands once.
 *
 * The lines that are the same at the start of both texts and at the end of both are matched first, as git
 * does, and the table is used only for what stands between them. A long output with one line changed shows
 * that one line and not everything after it, and the table is small enough because only what is left
 * between the start and end matches is measured.
 */
export function compare(before: string, after: string): CodeLine[] {
  const lines = (s: string) => (s === "" ? [] : s.replace(/\n$/, "").split("\n"));
  const a = lines(before);
  const b = lines(after);

  // Match what is the same at the start and at the end of both texts, and keep what is left between them.
  let start = 0;
  while (start < a.length && start < b.length && a[start] === b[start]) start++;
  let endA = a.length;
  let endB = b.length;
  while (endA > start && endB > start && a[endA - 1] === b[endB - 1]) {
    endA--;
    endB--;
  }
  const ra = a.slice(start, endA);
  const rb = b.slice(start, endB);

  // For very long output only what is left is matched, so that the page stays quick.
  const small = ra.length * rb.length <= 1_000_000;
  const common = Array.from({ length: ra.length + 1 }, () => new Uint32Array(small ? rb.length + 1 : 1));
  const at = (i: number, j: number): number => (small ? (common[i]?.[j] ?? 0) : 0);
  if (small)
    for (let i = ra.length - 1; i >= 0; i--) {
      const row = common[i];
      if (row) for (let j = rb.length - 1; j >= 0; j--) row[j] = ra[i] === rb[j] ? at(i + 1, j + 1) + 1 : Math.max(at(i + 1, j), at(i, j + 1));
    }

  const out: CodeLine[] = [];
  for (let k = 0; k < start; k++) out.push({ before: k + 1, after: k + 1, text: a[k] ?? "" });
  let [i, j] = [0, 0];
  while (i < ra.length || j < rb.length) {
    if (i < ra.length && j < rb.length && ra[i] === rb[j]) out.push({ before: start + ++i, after: start + ++j, text: ra[i - 1] ?? "" });
    else if (i < ra.length && (j >= rb.length || at(i + 1, j) >= at(i, j + 1))) out.push({ before: start + ++i, text: ra[i - 1] ?? "" });
    else out.push({ after: start + ++j, text: rb[j - 1] ?? "" });
  }
  for (let k = endA; k < a.length; k++) out.push({ before: k + 1, after: k - endA + endB + 1, text: a[k] ?? "" });
  return out;
}
