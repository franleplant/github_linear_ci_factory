// Joining two branches can put an area in the list twice, and then it is in every menu twice.
import { deepStrictEqual, ok } from "node:assert";
import { globSync, readFileSync } from "node:fs";
import { test } from "node:test";

test("every area is listed once", () => {
  const text = readFileSync(new URL("../src/areas.ts", import.meta.url), "utf8");
  const [, list = ""] = /areas: Area\[\] = \[([^\]]*)\]/.exec(text) ?? [];
  const names = [...list.replace(/\/\/.*/g, "").matchAll(/\w+/g)].map((m) => m[0]);
  ok(names.length > 5, "the list was not found");
  deepStrictEqual(names, [...new Set(names)]);
});

test("no two areas open with the same letter", () => {
  const src = new URL("../src/", import.meta.url).pathname;
  const taken = new Map<string, string>();
  for (const file of globSync("areas/*/*.tsx", { cwd: src })) {
    // An area is described with its path, name, icon and letter, in this order.
    for (const [, path = "", key = ""] of readFileSync(src + file, "utf8").matchAll(/: Area = \{\n\s+path: "(\w+)",[^{}]*?\bkey: "(\w)"/g)) {
      ok(!taken.has(key), `${path} and ${taken.get(key)} are both opened with "g ${key}".`);
      taken.set(key, path);
    }
  }
  ok(taken.size > 15, "the areas were not found");
});
