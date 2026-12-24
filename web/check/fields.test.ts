// Every request that a screen makes holds only what its operation takes, and the check that says so
// finds what TypeScript lets through.
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { extras } from "./fields.ts";

test("no screen sends a field that its operation does not take", () => {
  const { found, looked } = extras(join(import.meta.dirname, ".."));
  assert.ok(looked > 1000, `only ${looked} inputs were found`);
  assert.deepEqual(found, []);
});

test("what TypeScript lets through is found, at any depth", () => {
  const root = mkdtempSync(join(tmpdir(), "fields-"));
  try {
    mkdirSync(join(root, "src/api"), { recursive: true });
    writeFileSync(join(root, "tsconfig.json"), '{ "compilerOptions": { "strict": true, "noEmit": true, "types": [] }, "include": ["src"] }');
    writeFileSync(
      join(root, "src/api/ops.gen.ts"),
      `export type Part = { size: number };
export interface Ops { "a.set": { input: { name: string; part?: Part | null; parts?: Part[]; any?: unknown; by?: Record<string, Part> } }; "a.get": { input: { id: string } } }`,
    );
    writeFileSync(
      join(root, "src/a.ts"),
      `import type { Ops } from "./api/ops.gen";
declare function call<O extends keyof Ops>(op: O, input: Ops[O]["input"]): void;
const read = { name: "a", version: 1 };
const { version, ...set } = read;
const big = { size: 1, more: 2 };
call("a.set", { ...read });
call("a.set", read);
call("a.set", { name: "a", part: big });
call("a.set", { name: "a", parts: [big] });
call("a.set", { name: "a", by: { x: big } });
call("a.set", { ...set, any: big, by: { x: { size: version } } });
call("a.get", { id: "a" });
`,
    );
    const at = extras(root).found.map((f) => f.replace("src/a.ts:", "").replace(": the operation does not take", ""));
    assert.deepEqual(at, ["6 version", "7 version", "8 part.more", "9 parts[].more", "10 by.x.more"]);
  } finally {
    rmSync(root, { recursive: true });
  }
});
