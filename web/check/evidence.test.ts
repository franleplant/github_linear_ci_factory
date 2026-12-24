// The rules behind the evidence screens: lining recordings up, reading states, finding differences.
import assert from "node:assert/strict";
import { test } from "node:test";
import { compare } from "../src/areas/evidence/compare.ts";
import { regions } from "../src/areas/evidence/picture.ts";
import { after, parts, whose } from "../src/areas/evidence/states.ts";
import { momentOf, place, together, total } from "../src/areas/evidence/step.ts";

const filmed = (captions: [number, string][]) => ({ scene: "x", captions: captions.map(([at, text]) => ({ at, text })) });

test("the side that is done with a step sooner waits for the other", () => {
  const before = filmed([[0, "opens"], [3000, "presses"], [4000, "sees"]]);
  const now = filmed([[0, "opens"], [3000, "types"], [6000, "presses"], [8000, "sees"]]);
  const s = together(before, now, { before: 7000, after: 12000 });
  assert.deepEqual(s.map((x) => [x.text, x.start, x.length]), [["opens", 0, 6000], ["presses", 6000, 2000], ["sees", 8000, 4000]]);
  assert.deepEqual(place(s, "before", 5000), { at: 3000, waits: true });
  assert.deepEqual(place(s, "after", 5000), { at: 5000, waits: false });
  assert.deepEqual([place(s, "before", 8500).at, place(s, "after", 8500).at], [4500, 8500]);
  assert.equal(momentOf(s, "before", 4500), 8500);
});

test("neither side ever runs backwards, skips or ends early", () => {
  let seed = 7;
  const random = (n: number) => (seed = (seed * 48271) % 2147483647) % n;
  for (let round = 0; round < 300; round++) {
    const make = () => {
      let at = 0;
      return filmed(Array.from({ length: random(6) }, () => [(at += random(4000)), `${random(4)}`] as [number, string]));
    };
    const [a, b] = [make(), make()];
    const last = (r: typeof a) => (r.captions.at(-1)?.at ?? 0) + random(3000);
    const lengths = { before: last(a), after: last(b) };
    const s = together(a, b, lengths);
    const end = total(s);
    for (const side of ["before", "after"] as const) {
      let was = 0;
      for (let at = 0; at <= end; at += 50) {
        const now = place(s, side, at).at;
        assert.ok(now >= was && now - was <= 50, `round ${round}, ${side} at ${at}: ${was} to ${now}`);
        was = now;
      }
      assert.equal(place(s, side, end).at, s.length ? lengths[side] : 0);
    }
  }
});

test("values that hold several are taken apart, and others stay whole", () => {
  assert.deepEqual(parts("(ann :> 0 @@ bo :> {1, 2})"), [["ann", "0"], ["bo", "{1, 2}"]]);
  assert.deepEqual(parts('[at |-> "a, b", to |-> <<1, 2>>]'), [["at", '"a, b"'], ["to", "<<1, 2>>"]]);
  assert.deepEqual(parts("(a :> (x :> 1 @@ y :> 2) @@ b :> 3)"), [["a", "(x :> 1 @@ y :> 2)"], ["b", "3"]]);
  for (const whole of ["3", '"has read"', "{a, b}", "(1 + 2)", "", "[1, 2]", "(a :> 1", "(a :> 1) @@ (b :> 2)"]) assert.equal(parts(whole), undefined, whole);
});

test("each step shows every value, and marks what it changed and whose it was", () => {
  const found = {
    steps: [
      { action: "Start", changes: [{ name: "total", after: "0" }, { name: "doing", after: "(ann :> 0 @@ bo :> 0)" }] },
      { action: "Pay", changes: [{ name: "doing", before: "(ann :> 0 @@ bo :> 0)", after: "(ann :> 0 @@ bo :> 1)" }] },
      { action: "Count", changes: [{ name: "total", before: "0", after: "1" }] },
    ],
  };
  assert.deepEqual(after(found, 1), [
    { name: "total", value: "0", changed: false },
    { name: "ann", of: "doing", value: "0", changed: false },
    { name: "bo", of: "doing", value: "1", was: "0", changed: true },
  ]);
  assert.deepEqual([0, 1, 2].map((n) => whose(found, n)), [undefined, "bo", undefined]);
  assert.equal(after(found, 2).find((c) => c.name === "total")?.was, "0");
});

test("two texts become one, and each side can be read back from it", () => {
  const texts = ["", "a\n", "a\nb\nc\n", "b\nc\nd\n", "a\nx\nc\nd", "c\nc\na\n"];
  for (const a of texts)
    for (const b of texts) {
      const all = compare(a, b);
      const read = (side: "before" | "after") => all.flatMap((l) => (l[side] == null ? [] : [l.text])).join("\n");
      assert.equal(read("before"), a.replace(/\n$/, ""));
      assert.equal(read("after"), b.replace(/\n$/, ""));
      // Each side counts 1, 2, 3 and so on without gaps (ticket:7atj7 review).
      for (const side of ["before", "after"] as const) {
        const n = all.filter((l) => l[side] != null).map((l) => l[side]);
        assert.deepEqual(n, n.map((_, k) => k + 1), `${side} for ${JSON.stringify(a)} and ${JSON.stringify(b)}`);
      }
    }
  assert.equal(compare("a\nb\nc\n", "a\nc\n").filter((l) => l.after == null || l.before == null).length, 1);
  // Long output with one line changed shows that one line, not everything after it (ticket:7atj7).
  const long = (n: number, line11: string) => Array.from({ length: n }, (_, i) => (i === 10 ? line11 : `line ${i + 1}`)).join("\n");
  const all = compare(long(1500, "line 11"), long(1500, "line 11 changed"));
  const different = all.filter((l) => l.before == null || l.after == null);
  assert.deepEqual(different.map((l) => l.text), ["line 11", "line 11 changed"]);
  const read = (side: "before" | "after") => all.flatMap((l) => (l[side] == null ? [] : [l.text])).join("\n");
  assert.equal(read("before"), long(1500, "line 11"));
  assert.equal(read("after"), long(1500, "line 11 changed"));
  // Identical texts with repeated lines show no change, short and long (ticket:7atj7 review).
  for (const same of ["a\na\n\n\n", Array.from({ length: 1500 }, () => "a\n\n\n").join("\n")])
    assert.deepEqual(compare(same, same).filter((l) => l.before == null || l.after == null).map((l) => l.text), []);
  // A long output with repeated lines where one line changed shows only what changed.
  const rep = (n: number, changed: boolean) => Array.from({ length: n }, (_, i) => (i === 10 && changed ? "one" : "a")).join("\n");
  const repAll = compare(rep(1500, false), rep(1500, true));
  assert.deepEqual(repAll.filter((l) => l.before == null || l.after == null).map((l) => l.text), ["a", "one"]);
  // Short outputs with repeated lines match exactly as on main (ticket:7atj7 review).
  const short = compare("ok\nok\nfail\nok\nok", "ok\nok\nok\nok\nok");
  assert.deepEqual(short.filter((l) => l.before == null || l.after == null).map((l) => l.text), ["fail", "ok"]);
  assert.equal(short.filter((l) => l.before != null && l.after != null).length, 4);
});

test("what differs between pictures is found, and what does not is not", () => {
  const picture = (width: number, height: number, dark: (x: number, y: number) => boolean) => {
    const data = new Uint8ClampedArray(width * height * 4).fill(255);
    for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) if (dark(x, y)) data.fill(0, (y * width + x) * 4, (y * width + x) * 4 + 3);
    return { data, width, height };
  };
  const empty = picture(120, 120, () => false);
  assert.deepEqual(regions(empty, picture(120, 120, () => false)), []);
  assert.deepEqual(regions(empty, picture(120, 120, (x, y) => x < 5 && y < 5)), [{ x: 0, y: 0, width: 0.1, height: 0.1 }]);
  assert.equal(regions(empty, picture(120, 120, (x, y) => (x < 5 && y < 5) || (x > 110 && y > 110))).length, 2);
  // Taller than before: the new part differs.
  assert.deepEqual(regions(empty, picture(120, 240, () => false)), [{ x: 0, y: 0.5, width: 1, height: 0.5 }]);
});
