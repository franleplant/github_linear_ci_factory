// What cannot simply be taken back says so before it is confirmed, or offers to undo it (QUAL-11).
// `Act`, `Asked` and the forms do that by themselves. A screen that calls such an operation on its
// own has to do it too, and is easy to miss.
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { ops } from "../src/api/ops.gen.ts";

const src = join(import.meta.dirname, "../src");
const lasting = new Set(Object.entries(ops).flatMap(([name, op]) => (op.destructive ? [name] : [])));

/** Calls of destructive operations that neither offer to undo it nor say how it is asked first. */
function silent(code: string): string[] {
  return [...code.matchAll(/\b(?:useAct|start|call|act)\("([\w.]+)"/g)].flatMap(({ 1: op = "", index }) => {
    const before = code.slice(0, index).split("\n");
    // Taking something back is what undoing does.
    const undoes = /\b(back|undo)\b[^\n]*$/.test(before.at(-1) ?? "");
    const said = /\/\/.*\b(undone|asked)\b/.test(before.slice(-4).join("\n"));
    return !lasting.has(op) || undoes || said ? [] : [`line ${before.length}: ${op}`];
  });
}

test("no screen does what is final without saying so or offering to undo it", () => {
  assert.ok(lasting.has("chat.delete") && !lasting.has("tickets.claim"), "the operations were not found");
  const files = readdirSync(src, { recursive: true, encoding: "utf8" }).filter((f) => /\.tsx?$/.test(f) && !f.endsWith(".gen.ts"));
  const all = files.flatMap((f) => silent(readFileSync(join(src, f), "utf8")).map((x) => `${f}, ${x}. Use Act, Asked or a form, or offer to undo it and say so in a comment.`));
  assert.deepEqual(all, []);
});

test("a call that says nothing is found", () => {
  assert.equal(silent('const remove = useAct("chat.delete");').length, 1);
  assert.equal(silent('void start("access.remove_member", { member });').length, 1);
  assert.equal(silent('const claim = useAct("tickets.claim");').length, 0);
  assert.equal(silent('// Can be undone below.\nconst add = useAct("access.add_to_team");').length, 0);
});
