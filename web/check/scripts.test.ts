// The browser scripts share one Plumbline when they run together, so what one invites or creates
// is there for the others. This finds shared names in a second, and not after ten minutes.
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

/** What only one script can have, with how scripts write it. */
const only: Record<string, RegExp> = {
  "email address": /["']([a-z.]+@example\.com)["']/g,
  // Also those a script makes with a function of its own, which takes the name after `request`.
  repository: /(?:Code\.create\(\w+, |Repository\.create\(\w+, |"code_create", \{ name: |\b(?:shop|change|start|work)\((?:page, )?request, )"([\w-]+)"/g,
  // The name of one that is gone stays its own.
  agent: /"agents_save", \{\s*text: [`'"]name = \\?"([\w -]+)/g,
  "model of an agent": /models: \[\{ name: "([\w-]+)"/g,
};
/** A team that several scripts create. All of them have to go on when it is there already. */
const refused = (scripts: Map<string, string>): string[] => {
  const by = new Map<string, { files: Set<string>; strict: Set<string> }>();
  for (const [file, code] of scripts)
    for (const m of code.matchAll(/"access_create_team", \{[^}\n]*handle: "([\w-]+)"[^}\n]*\}\)(\.catch\()?/g)) {
      const team = by.get(m[1] ?? "") ?? { files: new Set(), strict: new Set() };
      by.set(m[1] ?? "", team);
      team.files.add(file);
      const before = code.slice(code.lastIndexOf("\n", m.index) + 1, m.index);
      if (!m[2] && !before.includes("if (")) team.strict.add(file);
    }
  return [...by].filter(([, t]) => t.files.size > 1 && t.strict.size > 0).map(([name, t]) => `The team ${name} is in ${[...t.files].join(" and ")}, and ${[...t.strict].join(" and ")} cannot go on when it is there already. Give it another handle.`);
};
const taken = (scripts: Map<string, string>): string[] =>
  Object.entries(only).flatMap(([what, written]) => {
    const by = new Map<string, string[]>();
    for (const [file, code] of scripts) for (const m of code.matchAll(written)) by.set(m[1] ?? "", [...(by.get(m[1] ?? "") ?? []), file]);
    // Two scripts in one file share as well. What is written there twice can be about the same person, but creates a repository or an agent twice.
    const many = (files: string[]) => (what === "repository" || what === "agent" ? files.length : new Set(files).size) > 1;
    return [...by].filter(([, files]) => many(files)).map(([name, files]) => `The ${what} ${name} is in ${[...new Set(files)].join(" and ")}, more than once. Give each script its own.`);
  });
/** An agent that one script describes and another lets join. The name stays taken when it is gone. */
const described = (scripts: Map<string, string>): string[] => {
  const names = (code: string, written: RegExp) => new Set([...code.matchAll(written)].map((m) => m[1] ?? ""));
  const all = [...scripts].map(([file, code]) => ({ file, own: names(code, /name = "([\w ]+)"\\nabout = /g), joined: names(code, /Agent\.join\(request, "([\w ]+)"/g) }));
  return all.flatMap(({ file, own }) => [...own].flatMap((name) => all.filter((o) => o.file !== file && o.joined.has(name)).map((o) => `The agent ${name} is in ${file} and ${o.file}. Give each script its own.`)));
};
test("each script has people, repositories, models and teams of its own", () => {
  const at = join(import.meta.dirname, "../e2e");
  const scripts = readdirSync(at).filter((f) => f.endsWith(".spec.ts"));
  assert.deepEqual(taken(new Map(scripts.map((f) => [f, readFileSync(join(at, f), "utf8")]))), []);
  assert.deepEqual(refused(new Map(scripts.map((f) => [f, readFileSync(join(at, f), "utf8")]))), []);
  assert.deepEqual(described(new Map(scripts.map((f) => [f, readFileSync(join(at, f), "utf8")]))), []);
});

test("a script takes away the model it stood in for, so that no other script is offered it", () => {
  const at = join(import.meta.dirname, "../e2e");
  const left = readdirSync(at).filter((f) => {
    const code = f.endsWith(".spec.ts") ? readFileSync(join(at, f), "utf8") : "";
    return code.includes("new Mind(") && !code.includes('"providers_disconnect"');
  });
  assert.deepEqual(left, []);
});

test("a name that two scripts use is found", () => {
  const one = 'mail("noor@example.com"); await Code.create(boss, "till", {}); use("code_create", { name: "shop" })';
  assert.equal(taken(new Map([["one", one], ["two", one.replace("till", "desk")]])).length, 2);
  assert.equal(taken(new Map([["one", 'mail("noor@example.com"); mail("noor@example.com")']])).length, 0);
  assert.equal(taken(new Map([["one", 'Code.create(boss, "till", {}); Code.create(boss, "till", {})']])).length, 1);
  const agent = 'use("agents_save", { text: `name = "Sorter"\\nabout = "Sorts"` })';
  assert.equal(taken(new Map([["one", agent], ["two", agent]])).length, 1);
  const team = 'await boss.use("access_create_team", { handle: "press", name: "Press" })';
  assert.equal(refused(new Map([["one", team], ["two", `${team}.catch(() => undefined)`]])).length, 1);
  assert.equal(refused(new Map([["one", `${team}.catch(() => 0)`], ["two", `${team}.catch(() => 0)`]])).length, 0);
  assert.equal(taken(new Map([["one", 'shop(request, "stall")'], ["two", 'change(page, request, "stall")']])).length, 1);
  const usher = 'text: `name = "Usher"\\nabout = "Leads people in"`';
  assert.equal(described(new Map([["one", usher], ["two", 'Agent.join(request, "Usher", "door")']])).length, 1);
});
