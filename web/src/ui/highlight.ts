// Colors for code. Grammars are large, so each is loaded when a file first needs it, and the
// text is always there before its colors.
import { useEffect, useState } from "react";

type Token = { content: string; color?: string | undefined };
export type Colored = Token[];

/** Lines after which the page gets to do something else. */
const STEP = 400;
/** Beyond this, colors cost more than they help. */
const MOST = 20_000;
const LONGEST = 2_000;

const byName: Record<string, string> = {
  dockerfile: "docker", containerfile: "docker", makefile: "make", gnumakefile: "make", justfile: "just",
  "cmakelists.txt": "cmake", ".gitignore": "ini", ".gitattributes": "ini", ".env": "dotenv", "cargo.lock": "toml", "flake.lock": "json",
};
const byEnd: Record<string, string> = { mts: "ts", cts: "ts", mjs: "js", cjs: "js", lean: "lean", h: "c", hpp: "cpp", hh: "cpp", cc: "cpp", ipynb: "json", svg: "xml", tla: "latex", pyi: "py", bzl: "py", htm: "html", kts: "kotlin" };

type Shiki = typeof import("shiki");
let shiki: Promise<Shiki> | undefined;
type Highlighter = Awaited<ReturnType<Shiki["createHighlighter"]>>;
let ready: Promise<Highlighter> | undefined;

/** The grammar for a path, or for a word such as the one after ``` in Markdown. */
async function grammar(path: string): Promise<{ h: Highlighter; lang: string } | undefined> {
  const file = path.split("/").pop()?.toLowerCase() ?? "";
  const end = file.split(".").pop() ?? "";
  const name = byName[file] ?? byEnd[end] ?? end;
  shiki ??= import("shiki");
  const s = await shiki;
  if (!(name in s.bundledLanguages)) return undefined;
  ready ??= s.createHighlighter({ themes: [s.createCssVariablesTheme({ name: "plumbline", variablePrefix: "--code-" })], langs: [], engine: s.createJavaScriptRegexEngine({ forgiving: true }) });
  const h = await ready;
  await h.loadLanguage(name as keyof typeof s.bundledLanguages);
  return { h, lang: name };
}

/** The colored lines of a text, as far as they are known yet. */
export function useColors(text: string, path: string): Colored[] {
  const [colors, setColors] = useState<{ of: string; lines: Colored[] }>({ of: "", lines: [] });
  const key = `${path}\0${text}`;
  useEffect(() => {
    let stopped = false;
    const run = async () => {
      const g = await grammar(path);
      const lines = text.split("\n");
      if (!g || lines.length > MOST) return;
      let state: ReturnType<Highlighter["getLastGrammarState"]> | undefined;
      const out: Colored[] = [];
      for (let at = 0; at < lines.length && !stopped; at += STEP) {
        const part = lines.slice(at, at + STEP).join("\n");
        const done = g.h.codeToTokens(part, { lang: g.lang as never, theme: "plumbline", tokenizeMaxLineLength: LONGEST, ...(state ? { grammarState: state } : {}) });
        state = done.grammarState;
        out.push(...done.tokens);
        setColors({ of: key, lines: [...out] });
        await new Promise((r) => setTimeout(r));
      }
    };
    // Without colors the text is still all there.
    void run().catch(() => undefined);
    return () => {
      stopped = true;
    };
  }, [key]);
  return colors.of === key ? colors.lines : [];
}
