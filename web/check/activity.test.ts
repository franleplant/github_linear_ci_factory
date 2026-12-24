// Every kind of change has a sentence for the Activity page, or is left out of it on purpose.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { events } from "../src/api/ops.gen.ts";

const read = (file: string) => readFileSync(new URL(`../src/areas/${file}`, import.meta.url), "utf8");
const kinds = (code: string) => [...code.matchAll(/^ {2}"([a-z_]+\.[a-z_]+)": /gm)].map((m) => m[1] ?? "");

test("every kind of change is said once", () => {
  const all = [...kinds(read("activity/said.ts")), ...kinds(read("activity/lines.tsx"))];
  // Tickets and pull requests say what happened to them in their own histories. For chat see `kinds`.
  const missing = Object.keys(events).filter((k) => !/^(ticket|pull|chat)\./.test(k) && !all.includes(k));
  assert.deepEqual(missing, [], "add a sentence to web/src/areas/activity/said.ts");
  assert.deepEqual(all.filter((k, i) => all.indexOf(k) !== i), []);
  assert.deepEqual(all.filter((k) => !(k in events)), []);
});
