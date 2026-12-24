// What is fetched on demand is not fetched at the start all the same, because something that is there
// from the start imports a word from it (QUAL-1). Bundling does not say so: everything still works.
import assert from "node:assert/strict";
import { existsSync, readFileSync, statSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { test } from "node:test";

const src = join(import.meta.dirname, "../src");
const file = (from: string, to: string) => ["", ".ts", ".tsx", "/index.ts", "/index.tsx"].map((end) => join(dirname(from), to) + end).find((f) => existsSync(f) && statSync(f).isFile());

/** Files that `first` needs before it can do anything, each with the one that asked for it, and those that wait. */
function reach(first: string): { now: Map<string, string>; later: Set<string> } {
  const now = new Map([[first, ""]]);
  const later = new Set<string>();
  for (const at of now.keys()) {
    const code = readFileSync(at, "utf8");
    const found = (as: RegExp) => [...code.matchAll(as)].flatMap((m) => file(at, m[1] ?? "") ?? []);
    for (const f of found(/^(?:import|export)\s+(?!type\b)(?:[^"';]*?from\s*)?"(\.[^"]+)"/gm)) if (/\.tsx?$/.test(f) && !now.has(f)) now.set(f, at);
    for (const f of found(/\bimport\("(\.[^"]+)"\)/g)) later.add(f);
  }
  return { now, later };
}

test("nothing that waits until it is needed is there from the start", () => {
  const { now, later } = reach(join(src, "start.tsx"));
  assert.ok(now.size > 50 && later.size > 20, "the imports were not found");
  const early = [...later].filter((f) => now.has(f)).map((f) => `${relative(src, f)} is imported by ${relative(src, now.get(f) ?? "")}. Move what that needs into a file of its own.`);
  assert.deepEqual(early, []);
});
