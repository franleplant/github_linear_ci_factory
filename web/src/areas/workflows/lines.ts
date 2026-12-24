// Reading what programs write for a terminal: colours, and parts that can be folded.

export type Piece = { text: string; look: string };

const COLORS: Record<number, string> = { 1: "bad", 2: "good", 3: "warn", 4: "chalk", 5: "chalk", 6: "chalk" };

/** Splits a line at its colour codes. Only what our own palette can show is kept. */
export function pieces(line: string): Piece[] {
  const out: Piece[] = [];
  let color = "";
  let bold = false;
  let faint = false;
  // What a progress bar wrote over itself is not shown.
  const last = line.replace(/\r+$/, "").split("\r").pop() ?? "";
  let at = 0;
  const push = (text: string) => {
    // biome-ignore lint/suspicious/noControlCharactersInRegex: these are what terminals understand.
    const clean = text.replace(/[\u0000-\u0008\u000b-\u001f]/g, "");
    const look = [color, bold && "bold", faint && "muted"].filter(Boolean).join(" ");
    if (clean) out.push({ text: clean, look });
  };
  // Commands to a terminal: ones that end in a letter, character-set designations (escape, one of ( ) * +,
  // and a letter or digit), and titles and links that end with a bell or with escape and backslash, as some
  // programs do.
  for (const m of last.matchAll(/\u001b(?:\][^\u0007]*?(?:\u0007|\u001b\\|$)|\[([0-9;?]*)([@-~])?|[\]()\*+][0-9A-Za-z]|.)/g)) {
    push(last.slice(at, m.index));
    at = m.index + m[0].length;
    if (m[2] !== "m") continue;
    const codes = (m[1] || "0").split(";").map(Number);
    for (let i = 0; i < codes.length; i++) {
      const c = codes[i] ?? 0;
      if (c === 0) [color, bold, faint] = ["", false, false];
      else if (c === 1) bold = true;
      else if (c === 2) faint = true;
      else if (c === 22) [bold, faint] = [false, false];
      else if (c === 39) color = "";
      else if ((c >= 30 && c <= 37) || (c >= 90 && c <= 97)) {
        color = COLORS[c % 10] ?? "";
        if (c === 90) faint = true;
      } else if (c === 38 || c === 48) i += codes[i + 1] === 5 ? 2 : 4;
    }
  }
  push(last.slice(at));
  return out;
}

export const plain = (line: string): string =>
  pieces(line)
    .map((p) => p.text)
    .join("");

export type Line = { n: number; text: string; error?: boolean };
/** A line, or lines that a program said belong together. */
export type Part = { line: Line } | { title: string; from: number; lines: Line[]; open: boolean };

/**
 * Finds the parts that programs mark with `::group::Title` and `::endgroup::`, as many build tools
 * do. A part with an error in it, or with the line someone was sent to, starts open.
 */
export function fold(lines: Line[], shown?: number): Part[] {
  const out: Part[] = [];
  let part: Extract<Part, { title: string }> | undefined;
  for (const l of lines) {
    const text = plain(l.text);
    const start = /^(?:::group::|##\[group\])(.*)$/.exec(text);
    if (start) {
      part = { title: start[1] ?? "", from: l.n, lines: [], open: l.n === shown };
      out.push(part);
    } else if (/^(?:::endgroup::|##\[endgroup\])/.test(text)) part = undefined;
    else if (part) {
      part.lines.push(l);
      part.open ||= Boolean(l.error) || l.n === shown;
    } else out.push({ line: l });
  }
  return out;
}
