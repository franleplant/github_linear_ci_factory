// The browser scripts share one Plumbline when they run together, so what one invites or creates
// is there for the others. This finds shared names in a second, and not after ten minutes.
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

/** What only one script can have, with how scripts write it. */
const only: Record<string, RegExp> = {
  "email address": /["']([a-z.]+@example\.com)["']/g,
  repository: /(?:Code\.create\(\w+, |Repository\.create\(\w+, |"code_create", \{ name: |Shop\.open\(page, request, )"([\w-]+)"/g,
  "model of an agent": /models: \[\{ name: "([\w-]+)"/g,
};
const taken = (scripts: Map<string, string>): string[] =>
  Object.entries(only).flatMap(([what, written]) => {
    const by = new Map<string, Set<string>>();
    for (const [file, code] of scripts) for (const m of code.matchAll(written)) by.set(m[1] ?? "", (by.get(m[1] ?? "") ?? new Set()).add(file));
    return [...by].filter(([, files]) => files.size > 1).map(([name, files]) => `The ${what} ${name} is in ${[...files].join(" and ")}. Give each script its own.`);
  });

test("each script has people, repositories and models of its own", () => {
  const at = join(import.meta.dirname, "../e2e");
  const scripts = readdirSync(at).filter((f) => f.endsWith(".spec.ts"));
  assert.deepEqual(taken(new Map(scripts.map((f) => [f, readFileSync(join(at, f), "utf8")]))), []);
});

test("a name that two scripts use is found", () => {
  const one = 'mail("noor@example.com"); await Code.create(boss, "till", {}); use("code_create", { name: "shop" })';
  assert.equal(taken(new Map([["one", one], ["two", one.replace("till", "desk")]])).length, 2);
  assert.equal(taken(new Map([["one", one + one]])).length, 0);
});
