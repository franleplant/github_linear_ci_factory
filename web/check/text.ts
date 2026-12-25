// Checks every text and style in the web app, by reading the code:
//
// - Text on screen goes through `t`, `plural` or `rich`, so it can be translated (QUAL-9).
// - Times and numbers are written by `text.ts`, in the reader's language, and a day is theirs (QUAL-9).
// - Texts, and what the server says in refusals, use the words of PRODUCT.md, section 4, and no
//   filler (QUAL-12).
// - Styles use the visual language's names, and work from right to left (QUAL-8, QUAL-9).
// - A class has its style in one file, because all styles are loaded together.
// - Operations with the same verb start with the same word (NAV-1).
//
// `node web/check/text.ts` prints what is wrong. `--list` prints every text, for a translator.
import { readFileSync, readdirSync } from "node:fs";
import { join, relative } from "node:path";
import { parseAst } from "vite";
import { ops } from "../src/api/ops.gen.ts";
import { verbs } from "../src/ui/verbs.ts";

type Any = Record<string, unknown> & { type?: string; start?: number };

/** A word people here do not use, and the one they do. */
const WORDS: [RegExp, string][] = [
  [/\bissues?\b/i, "ticket"],
  [/\bmerge requests?\b/i, "pull request"],
  [/\bPRs?\b/, "pull request"],
  [/\bpipelines?\b/i, "workflow"],
  [/\brepos?\b/i, "repository"],
  [/\borgs?\b/i, "organization"],
  [/\bworkspaces?\b/i, "organization"],
  [/\bnon-?human\b/i, "agent"],
  [/\bwebhooks?\b/i, "outgoing web request"],
  [/\bsuccess(fully|ful)?\b/i, "say what is now true"],
  [/\b(oops|whoops|uh-oh|sorry|please)\b/i, "say what happened and what to do"],
  [/\bsomething went wrong\b/i, "say what happened and what to do"],
  [/\binvalid\b/i, "say what is not right about it"],
  [/\b(leverage|utili[sz]e|seamless(ly)?)\b/i, "plain words"],
  [/!$/, "a full stop"],
  [/(\.\.\.|…)$/, "no dots: say what is happening"],
];
/** What is typed as it is, not read: an address, a name with a colon or a dot, or text in backticks. */
const TYPED = /`[^`]*`|\S*\w[.:/]\S*[\w…]\S*/g;

export function wordsIn(text: string): string[] {
  const read = text.replace(TYPED, "0");
  return WORDS.filter(([w]) => w.test(read)).map(([w, use]) => `"${text}" has "${w.exec(read)?.[0]}". Use: ${use}.`);
}

/** Attributes and properties that people read. */
const READ = new Set(["label", "title", "placeholder", "alt", "aria-label", "aria-description", "aria-roledescription", "hint", "submit", "done", "name", "note"]);
/** Where `name` and `title` are not text: a form field, or an icon. */
const FIELD = new Set(["input", "select", "textarea", "TextField", "SelectField", "CheckField", "ThingsField", "Picker", "ComboBox"]);
const letters = (s: unknown): s is string => typeof s === "string" && /\p{L}{2}/u.test(s);

/** Operations that replace something others can change too. */
const EDITS = /^(?!account\.).*\.(set|change|update|edit|correct|rename)(_|$)/;

export function check(code: string, file: string): { problems: string[]; texts: string[] } {
  const problems: string[] = [];
  const texts: string[] = [];
  /** What people may type to find something: words of other tools belong there, and nobody reads them. */
  const typed = new Set<string>();
  const say = (n: Any, what: string) => problems.push(`${file}:${code.slice(0, n.start ?? 0).split("\n").length}: ${what}`);
  const raw = (n: Any, value: string) => say(n, `"${value.trim().slice(0, 60)}" is shown but cannot be translated. Write t("…").`);
  const literal = (n: unknown): string | undefined => {
    const x = n as Any | null;
    if (x?.type === "Literal" && letters(x.value)) return x.value;
    if (x?.type === "TemplateLiteral") {
      const text = (x.quasis as { value: { cooked: string } }[]).map((q) => q.value.cooked).join(" ");
      if (/\p{L}{2,}\s+\p{L}{2,}/u.test(text)) return text;
    }
    return undefined;
  };
  /** Text a JSX expression would show: `a ? "x" : "y"`, `a && "x"`. */
  const shown = (n: unknown): void => {
    const x = n as Any | null;
    const text = literal(x);
    if (x && text) raw(x, text);
    if (x?.type === "ConditionalExpression") [x.consequent, x.alternate].forEach(shown);
    if (x?.type === "LogicalExpression") shown(x.right);
  };
  const walk = (n: unknown, element = ""): void => {
    if (Array.isArray(n)) return n.forEach((x) => walk(x, element));
    if (!n || typeof n !== "object") return;
    const x = n as Any;
    if (x.type === "Property" && (x.key as Any)?.name === "also") {
      const said = ((x.value as Any).arguments as Any[] | undefined)?.[0]?.value;
      if (typeof said === "string") typed.add(said);
    }
    if (x.type === "JSXText" && letters(x.value)) raw(x, x.value);
    if (x.type === "JSXElement") {
      const name = (x.openingElement as { name: { name?: string } }).name.name ?? "";
      const given = ((x.openingElement as Any).attributes as Any[]).map((a) => [String((a.name as Any)?.name), (a.value as Any | null)?.value] as const);
      const op = given.find(([n]) => n === "op")?.[1];
      if ((name === "Form" || name === "FormButton") && typeof op === "string" && EDITS.test(op) && !given.some(([n]) => n === "editing"))
        say(x, `${op} changes what is there, so two people could overwrite each other. Say what it edits: editing="ticket:…".`);
      walk(x.openingElement, name);
      for (const c of x.children as Any[]) {
        if (c.type === "JSXExpressionContainer") shown(c.expression);
        walk(c, name);
      }
      return;
    }
    if (x.type === "JSXAttribute") {
      const name = String((x.name as Any).name);
      const value = x.value as Any | null;
      if (READ.has(name) && !(name === "name" && FIELD.has(element))) shown(value?.type === "JSXExpressionContainer" ? value.expression : value);
    }
    if (x.type === "CallExpression") {
      const called = (x.callee as Any).name;
      const [first, second] = x.arguments as Any[];
      if (called === "t" || called === "rich") {
        if (first?.type === "Literal" && typeof first.value === "string") texts.push(first.value);
        else if (first?.type === "TemplateLiteral") say(x, "a translator cannot see what is inside `…`. Write t(\"… {name}\", { name }).");
      }
      if (called === "plural" && second?.type === "ObjectExpression")
        for (const p of second.properties as Any[]) if (letters((p.value as Any)?.value)) texts.push(String((p.value as Any).value));
      if (called === "toast" && first?.type === "ObjectExpression")
        for (const p of first.properties as Any[]) if ((p.key as Any)?.name === "text") shown(p.value);
    }
    for (const [k, v] of Object.entries(x)) if (k !== "type") walk(v, element);
  };
  // Those two are where it is done right, once for everyone.
  if (!/src\/(text|formats)\.ts$/.test(file))
    for (const { 0: found, index } of code.matchAll(/new Intl\.(DateTime|Number|RelativeTime|List)Format\(|\.toLocale\w*String\(|toISOString\(\)\.(slice|split|substring)\(/g))
      say({ start: index }, `"${found}" can show another language or another day than the reader's. Use moment, dayAt, number or list from text.ts.`);
  walk(parseAst(code, { lang: file.endsWith("x") ? "tsx" : "ts" }));
  for (const text of texts) if (!typed.has(text)) for (const w of wordsIn(text)) problems.push(`${file}: ${w}`);
  return { problems, texts };
}

/** Sentences in the server's code, which are its refusals, with what is filled in as {0}, {1}. */
export function sentences(rust: string): string[] {
  const code = rust.replace(/#\[cfg\(test\)\][\s\S]*$/, "").replace(/^\s*\/\/.*$/gm, "");
  const out: string[] = [];
  for (const m of code.matchAll(/"((?:[^"\\]|\\[\s\S])*)"/g)) {
    let n = 0;
    const text = (m[1] ?? "")
      .replace(/\\\n\s*/g, "")
      .replace(/\\"/g, '"')
      .replace(/\{[^}\s]*\}/g, () => `{${n++}}`);
    // What is missing, which `not_found` puts in the middle of its sentence.
    const missing = /not_found\(\s*$/.test(code.slice(0, m.index));
    if (missing || /^[A-Z`{][^\n]* [^\n]*\.$/.test(text)) out.push(text);
  }
  return out;
}

const SIDES = /(?:^|[;{\s])((?:margin|padding|border)-(?:left|right)(?:-\w+)?|left|right|float)\s*:|text-align\s*:\s*(left|right)/;
/** Shorthands with four values say left and right without naming them. */
const FOUR = /(?:^|[;{\s])(?:margin|padding|inset)\s*:\s*((?:calc\([^;]*?\)\)?|var\([^)]*\)|\S+)(?:\s+(?:calc\([^;]*?\)\)?|var\([^)]*\)|[^\s;]+)){3})\s*[;}]/;
export function checkStyle(css: string, file: string): string[] {
  const problems: string[] = [];
  const language = file.endsWith("ui/tokens.css");
  css
    .replace(/\/\*[\s\S]*?\*\//g, (c) => c.replace(/[^\n]/g, " "))
    .split("\n")
    .forEach((line, i) => {
      const say = (what: string) => problems.push(`${file}:${i + 1}: ${what}`);
      const side = SIDES.exec(line);
      if (side) say(`"${(side[1] ?? side[2])?.trim()}" is wrong from right to left. Use inline-start and inline-end.`);
      const four = FOUR.exec(line)?.[1]?.split(/\s+(?![^(]*\))/);
      if (four && four[1] !== four[3] && !line.includes('[dir="rtl"]') && !line.includes("rtl:")) say("four different sides are wrong from right to left. Use padding-inline and padding-block.");
      if (!language && /#[0-9a-f]{3,8}\b|\b(rgb|hsl|oklch)a?\((?!from)/i.test(line) && !/light-dark|--lift|:has/.test(line)) say("a raw color. Use a name from ui/tokens.css.");
      if (/font-size\s*:\s*\d+(\.\d+)?px/.test(line)) say("a size in pixels does not grow with the reader's settings. Use a name from ui/tokens.css.");
    });
  return problems;
}

/** What styles are for: every selector, with the classes in it. */
export const selectors = (css: string): { selector: string; classes: string[] }[] =>
  [...css.replace(/\/\*[\s\S]*?\*\//g, "").matchAll(/(?:^|[{};])([^{};@]+)\{/g)]
    .flatMap((m) => (m[1] ?? "").split(/,(?![^(]*\))/))
    .map((s) => ({ selector: s.trim(), classes: [...s.matchAll(/\.([a-z][\w-]*)/gi)].map((c) => c[1] ?? "") }));

/** All styles count on every page. So those of an area need a class in them that is in no other file, or they would change other areas too. */
export function reaching(files: Map<string, string>): string[] {
  const where = new Map<string, Set<string>>();
  for (const [file, css] of files) for (const c of selectors(css).flatMap((s) => s.classes)) where.set(c, (where.get(c) ?? new Set()).add(file));
  return [...files]
    .filter(([file]) => file.startsWith("web/src/areas/"))
    .flatMap(([file, css]) => selectors(css).filter((s) => !s.selector.endsWith("%") && !["from", "to"].includes(s.selector) && !s.classes.some((c) => where.get(c)?.size === 1)).map((s) => {
      const others = [...new Set(s.classes.flatMap((c) => [...(where.get(c) ?? [])]))].filter((f) => f !== file);
      return `${file}: "${s.selector}" counts in every area${others.length ? `, and ${others.join(" and ")} has the same class` : ""}. Use a class of its own, such as one that begins with the area's name, or share the style in web/src/ui/parts.css.`;
    }));
}

/** What forms say they edit, such as `ticket:`, where it is written in the code. */
export const edited = (code: string): string[] => [...code.matchAll(/\bediting=\{?[^"`>}]*["`]([a-z_]+:?)/g)].map((m) => m[1] ?? "");

const root = join(import.meta.dirname, "..");
const files = readdirSync(join(root, "src"), { recursive: true, withFileTypes: true })
  .filter((f) => f.isFile() && !f.name.endsWith(".gen.ts"))
  .map((f) => join(f.parentPath, f.name));

if (process.argv[1] === import.meta.filename) {
  const problems: string[] = [];
  const texts = new Set<string>();
  const subjects = new Map<string, string>();
  const styles = new Map<string, string>();
  for (const path of files) {
    const file = relative(join(root, ".."), path);
    if (/\.tsx?$/.test(path)) {
      const code = readFileSync(path, "utf8");
      const r = check(code, file);
      for (const s of edited(code)) subjects.set(s, file);
      problems.push(...r.problems);
      for (const x of r.texts) texts.add(x);
    } else if (path.endsWith(".css")) {
      const css = readFileSync(path, "utf8");
      problems.push(...checkStyle(css, file));
      styles.set(file, css);
    }
  }
  problems.push(...reaching(styles));
  const crates = join(root, "../crates");
  // Not the simulation and the repository tasks, which nobody using Plumbline sees.
  for (const crate of readdirSync(crates).filter((c) => c !== "sim" && c !== "xtask"))
    for (const f of readdirSync(join(crates, crate, "src"), { recursive: true }).map(String).filter((f) => f.endsWith(".rs"))) {
      const code = readFileSync(join(crates, crate, "src", f), "utf8");
      for (const s of subjects.keys()) if (code.includes(`"${s}`)) subjects.delete(s);
      for (const text of sentences(code)) {
        texts.add(text);
        for (const w of wordsIn(text)) problems.push(`crates/${crate}/src/${f}: ${w}`);
      }
    }
  for (const [s, file] of subjects) problems.push(`${file}: no event is about "${s}", so changes to it would not be noticed. Use the subject that the operation gives to tx.emit.`);
  for (const [op, { title, about }] of Object.entries(ops)) {
    texts.add(title);
    for (const w of [...wordsIn(title), ...wordsIn(about)]) problems.push(`operation ${op}: ${w}`);
    // There a claim is what a change says of itself, and nothing that someone does.
    const verb = op === "evidence.claim_history" ? "" : (op.split(".")[1]?.split("_")[0] ?? "");
    const starts = verb in verbs ? verbs[verb as keyof typeof verbs].starts : "";
    if (!title.startsWith(starts)) problems.push(`operation ${op}: "${title}" should start with "${starts}", as every other "${verb}" does. See web/src/ui/verbs.ts.`);
  }
  if (process.argv.includes("--list")) console.log(JSON.stringify(Object.fromEntries([...texts].sort().map((x) => [x, ""])), null, 2));
  else if (problems.length === 0) console.log(`${texts.size} texts, all of them translatable and in plain words.`);
  else {
    console.error(problems.join("\n"));
    process.exitCode = 1;
  }
}
