// Suggestions and mistakes in a workflow's text (WF-6). Pure, so that it can be checked by itself.

/** The parts of a JSON schema that are used here. */
export type Schema = {
  $defs?: Record<string, Schema>;
  $ref?: string;
  type?: string | string[];
  description?: string;
  properties?: Record<string, Schema>;
  items?: Schema;
  anyOf?: Schema[];
  oneOf?: Schema[];
  allOf?: Schema[];
  enum?: unknown[];
  const?: unknown;
};
export type Field = { about: string; kind: string; values?: string[]; of: Schema };

/** What a schema is really about, past references and "or nothing". */
function follow(root: Schema, s: Schema): Schema {
  const by = s.$ref && root.$defs?.[s.$ref.split("/").pop() ?? ""];
  if (by) return follow(root, by);
  const some = s.anyOf?.find((x) => x.type !== "null") ?? (s.allOf?.length === 1 ? s.allOf[0] : undefined);
  return some && !s.properties ? follow(root, some) : s;
}
const wordsOf = (s: Schema): string[] => (s.enum ?? s.oneOf?.flatMap((x) => x.enum ?? (x.const === undefined ? [] : [x.const])) ?? []).filter((x) => typeof x === "string");

/** The fields of a table such as `steps.act`, with what each is for. */
export function fieldsOf(root: Schema, table: string): Record<string, Field> {
  let at = follow(root, root);
  for (const name of table.split(".").filter(Boolean)) {
    const next = follow(root, at.properties?.[name] ?? {});
    at = next.items ? follow(root, next.items) : next;
  }
  const out: Record<string, Field> = {};
  for (const [name, s] of Object.entries(at.properties ?? {})) {
    const of = follow(root, s);
    const words = wordsOf(of.items ? follow(root, of.items) : of);
    const type = [of.type].flat().find((x) => x !== "null");
    out[name] = { about: s.description ?? of.description ?? "", kind: words.length && !of.items ? "string" : (type ?? ""), of, ...(words.length ? { values: words } : type === "boolean" ? { values: ["true", "false"] } : {}) };
  }
  return out;
}
/** What to write before and after the place where the value goes. */
export function starting(f: Field): [string, string] {
  if (f.kind === "string") return ['"', '"'];
  if (f.kind === "array") return f.of.items?.type === "string" ? ['["', '"]'] : ["[{ ", " }]"];
  if (f.kind === "object") return ["{ ", " }"];
  return ["", ""];
}

/** The table that the text before a position is in, and the key and value being written there. */
export type Spot = { table: string; key?: string; typed: string; inText: boolean };

/** Reads backwards from a position. Good enough for writing, and never wrong about what it changes. */
export function spot(before: string): Spot {
  let table = "";
  let within: string | undefined;
  let triple = false;
  const lines = before.split("\n");
  const line = lines.pop() ?? "";
  for (const l of lines) {
    for (const _ of l.matchAll(/"""|'''/g)) triple = !triple;
    if (triple) continue;
    const head = /^\s*\[\[?\s*([\w.-]+)\s*\]?\]/.exec(l);
    if (head) [table, within] = [head[1] ?? "", undefined];
    // A list or a table that goes on over several lines.
    const open = /^\s*([\w-]+)\s*=\s*[[{][^\]}]*$/.exec(l);
    if (open) within = open[1];
    else if (/^\s*[\]}]/.test(l)) within = undefined;
  }
  if (triple) return { table, ...(within ? { key: within } : {}), typed: "", inText: true };
  const outer = /^\s*([\w-]+)\s*=\s*(.*)$/s.exec(line);
  const inner = (path: string, key: string) => (path ? `${path}.${key}` : key);
  // Inside `{ … }`, on this line or since an earlier one, the last key counts.
  const braces = outer ? depth(outer[2] ?? "") : 0;
  if (outer && braces === 0) return value(table, outer[1] ?? "", outer[2] ?? "");
  if (outer || within) {
    const name = outer?.[1] ?? within ?? "";
    const rest = outer ? (outer[2] ?? "") : line;
    if (outer || rest.includes("{")) {
      const last = /(?:^|[{,])\s*(?:([\w-]+)\s*=\s*)?([^{},]*)$/.exec(rest);
      const path = [name, ...opened(rest)].reduce(inner, table);
      return last?.[1] ? value(path, last[1], last[2] ?? "") : { table: path, typed: (last?.[2] ?? "").trimStart(), inText: false };
    }
    return value(table, name, rest);
  }
  const head = /^\s*\[\[?([\w.-]*)$/.exec(line);
  if (head) return { table: "[", typed: head[1] ?? "", inText: false };
  return { table, typed: line.trimStart(), inText: false };
}
function value(table: string, key: string, text: string): Spot {
  const quotes = [...text.matchAll(/"/g)].length;
  const typed = quotes % 2 ? text.slice(text.lastIndexOf('"') + 1) : (/[\w.@-]*$/.exec(text)?.[0] ?? "");
  return { table, key, typed, inText: quotes % 2 === 1 };
}
/** The keys of the tables in `text` that are still open below the first, such as `input` in `{ op = "…", input = { `. */
const opened = (text: string): string[] => {
  const keys: string[] = [];
  for (const m of text.replace(/"(?:[^"\\]|\\.)*"?/g, "").matchAll(/(?:([\w-]+)\s*=\s*)?\{|\}/g)) {
    if (m[0] === "}") keys.pop();
    else keys.push(m[1] ?? "");
  }
  return keys.filter(Boolean);
};
const depth = (text: string): number => {
  let n = 0;
  for (const c of text.replace(/"(?:[^"\\]|\\.)*"?/g, "")) n += c === "{" ? 1 : c === "}" ? -1 : 0;
  return n;
};

/** Where a mistake is, from the line the server names, or by finding the step and the field. */
export function lineOf(text: string, p: { line?: number | null; step?: number | null; field: string }): number {
  if (p.line) return p.line;
  const lines = text.split("\n");
  let from = 0;
  if (p.step !== null && p.step !== undefined) {
    let n = -1;
    from = lines.findIndex((l) => /^\s*\[\[\s*steps\s*\]\]/.test(l) && ++n === p.step);
    if (from < 0) return 1;
  }
  const next = lines.findIndex((l, i) => i > from && /^\s*\[\[/.test(l));
  const end = p.step === null || p.step === undefined ? lines.length : next < 0 ? lines.length : next;
  // The most particular name first: `limits.minutes` is under `[limits]` or written as `limits = {`.
  const names = p.field.split(/[.[\]]+/).filter((x) => x && !/^\d+$/.test(x) && x !== "steps");
  for (const name of names.reverse()) {
    const at = lines.findIndex((l, i) => i >= from && i < end && new RegExp(`(^|[\\s{,\\[])${name.replace(/\W/g, "\\$&")}\\s*(=|\\])`).test(l));
    if (at >= 0) return at + 1;
  }
  return from + 1;
}
