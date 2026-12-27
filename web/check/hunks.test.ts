import { test } from "node:test";
import assert from "node:assert/strict";
import type { Put, Stretch } from "../src/api/ops.gen.ts";
import { hunksOf } from "../src/areas/documents/hunks.ts";

const old = (runs: Stretch[]) => runs.filter((r) => r.fate !== "added").map((r) => r.text).join("");
const now = (runs: Stretch[]) => runs.filter((r) => r.fate !== "removed").map((r) => r.text).join("");
function applied(text: string, puts: Put[]): string {
  const from = [...text];
  let [out, at] = ["", 0];
  for (const p of puts) {
    assert.ok(p.at >= at, "in order");
    out += from.slice(at, p.at).join("") + (p.insert ?? "");
    at = p.at + (p.remove ?? 0);
  }
  return out + from.slice(at).join("");
}

test("each changed place has its heading and can be taken back alone", () => {
  const runs: Stretch[] = [
    { fate: "same", text: "## Till 😀\n\nUp to " },
    { fate: "removed", text: "50" },
    { fate: "added", text: "100" },
    { fate: "same", text: " euros.\n\n## Time\n\nIt takes a " },
    { fate: "removed", text: "week. Ask the bank." },
    { fate: "added", text: "day." },
    { fate: "same", text: "\n" },
  ];
  const [till, time, ...more] = hunksOf(runs);
  assert.equal(more.length, 0);
  assert.equal(till?.under, "Till 😀");
  assert.equal(time?.under, "Time");
  assert.equal(applied(now(runs), till?.back ?? []), "## Till 😀\n\nUp to 50 euros.\n\n## Time\n\nIt takes a day.\n");
  assert.equal(applied(now(runs), time?.back ?? []), "## Till 😀\n\nUp to 100 euros.\n\n## Time\n\nIt takes a week. Ask the bank.\n");
});

test("whatever changed, taking back every place gives the earlier text", () => {
  let seed = 7;
  const next = (n: number) => (seed = (seed * 48271) % 2147483647) % n;
  for (let round = 0; round < 3000; round++) {
    const runs: Stretch[] = [];
    for (let k = next(8); k >= 0; k--) {
      const fate = (["same", "added", "removed"] as const)[next(3)] ?? "same";
      let text = "";
      for (let n = next(5) + 1; n > 0; n--) text += ["a", "é", "😀", "\n", " ", "# b"][next(6)];
      const last = runs.at(-1);
      if (last?.fate === fate) last.text += text;
      else runs.push({ fate, text });
    }
    const all = hunksOf(structuredClone(runs)).flatMap((h) => h.back);
    // From the last to the first, so that no place moves before it is used.
    const text = all.toReversed().reduce((t, p) => applied(t, [p]), now(runs));
    assert.equal(text, old(runs), JSON.stringify(runs));
  }
});
