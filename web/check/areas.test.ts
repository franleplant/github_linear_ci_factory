// Joining two branches can put an area in the list twice, and then it is in every menu twice.
import { deepStrictEqual, ok } from "node:assert";
import { readFileSync } from "node:fs";
import { test } from "node:test";

test("every area is listed once", () => {
  const text = readFileSync(new URL("../src/areas.ts", import.meta.url), "utf8");
  const [, list = ""] = /areas: Area\[\] = \[([^\]]*)\]/.exec(text) ?? [];
  const names = [...list.replace(/\/\/.*/g, "").matchAll(/\w+/g)].map((m) => m[0]);
  ok(names.length > 5, "the list was not found");
  deepStrictEqual(names, [...new Set(names)]);
});
