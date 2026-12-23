// A list comes in pages. A screen that reads only the first one shows no more than about 100
// teams, people or repositories, and nothing on it says that there are others.
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

const src = join(import.meta.dirname, "../src");

/** The operations that say where their next page begins. */
function paged(ops: string): Set<string> {
  const each = [...ops.matchAll(/^ {2}"([\w.]+)": \{ input: /gm)];
  const text = (n: number) => ops.slice(each[n]?.index, each[n + 1]?.index);
  return new Set(each.filter((_, n) => /^ {2}after\?: /m.test(text(n)) && /^ {2}next\?: (string|number) \| null;/m.test(text(n).split("}; output: {")[1] ?? "")).map((m) => m[1] ?? ""));
}
/** Reads of a first page that neither go on to the next one nor say why the first is enough. */
function cut(code: string, lists: Set<string>): string[] {
  const goesOn = /\.next\b/.test(code);
  // People, teams and what they belong to are chosen from. A page that goes on in another list says nothing about these.
  const whole = /^(access\.members|access\.teams|code\.repositories|projects\.list)$/;
  return [...code.matchAll(/\buseRead\("([\w.]+)"/g)].flatMap(({ 1: op = "", index }) => {
    const before = code.slice(0, index).split("\n");
    const said = /first page/i.test(before.slice(-6).join("\n"));
    return !lists.has(op) || said || (goesOn && !whole.test(op)) ? [] : [`line ${before.length}: ${op}`];
  });
}

test("no screen leaves out the rest of a list without a word", () => {
  const lists = paged(readFileSync(join(src, "api/ops.gen.ts"), "utf8"));
  assert.ok(lists.has("access.teams") && lists.has("pulls.list") && !lists.has("access.me"), "the lists were not found");
  const files = readdirSync(src, { recursive: true, encoding: "utf8" }).filter((f) => /\.tsx?$/.test(f) && !f.endsWith(".gen.ts"));
  const all = files.flatMap((f) => cut(readFileSync(join(src, f), "utf8"), lists).map((x) => `${f}, ${x}. Use useAll, show More for its next page, or say in a comment why the first page is enough.`));
  assert.deepEqual(all, []);
});

test("a list that is cut off is found", () => {
  const lists = new Set(["access.teams", "pulls.list"]);
  assert.equal(cut('const a = useRead("access.teams", {});\nmore(b.next)', lists).length, 1);
  assert.equal(cut('const a = useRead("pulls.list", {});', lists).length, 1);
  assert.equal(cut('const a = useRead("pulls.list", {});\nmore(a.next)', lists).length, 0);
  assert.equal(cut('// The first page has the newest.\nconst a = useRead("pulls.list", {});', lists).length, 0);
});
