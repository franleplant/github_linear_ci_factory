/** The headings of a text with their places, except lines in code that look like one. */
export function headingsOf(text: string): { at: number; level: number; name: string }[] {
  const out = [];
  let at = 0;
  let fence = "";
  for (const line of text.split("\n")) {
    const mark = /^\s*(```|~~~)/.exec(line)?.[1] ?? "";
    if (mark && (!fence || fence === mark)) fence = fence ? "" : mark;
    const h = fence ? null : /^(#{1,3})\s+(.+?)\s*#*$/.exec(line);
    if (h) out.push({ at, level: h[1]?.length ?? 1, name: h[2]?.replace(/[*_`]/g, "") ?? "" });
    at += line.length + 1;
  }
  return out;
}
