import assert from "node:assert/strict";
import { test } from "node:test";
import type { Need } from "../src/api/ops.gen.ts";
import { amount, gather, unlike } from "../src/areas/home/alike.ts";

const need = (about: string, said?: string, key?: string): Need => ({ about, kind: "decision", title: "Pay this back?", ...(said ? { said } : {}), ...(key ? { alike: { key } } : {}) }) as unknown as Need;

test("the largest amount of money in a text is found however it is written, and other numbers are not money", () => {
  const value = (text: string) => amount(text)?.value;
  assert.equal(value("Order 4101, one cup. Paid 24 euros on 18 December."), 24);
  assert.equal(value("Order 3802. Paid 4,860 euros on 2 September, 12 euros for the parcel."), 4860);
  assert.equal(value("€1.234,50 and $3"), 1234.5);
  assert.equal(value("It cost $ 1,234.5."), 1234.5);
  assert.equal(value("Order 4101 of 18 December"), undefined);
});

test("one about far more money than the others, or without anything found, is unlike them", () => {
  const usual = ["24 euros", "31 euros", "58 euros"].map((s, i) => need(`decision:${i}`, s));
  assert.deepEqual([...unlike([...usual, need("decision:9", "Paid 4,860 euros"), need("decision:8")])], [
    ["decision:8", "nothing_found"],
    ["decision:9", { amount: "4,860 euros" }],
  ]);
  // Three say nothing about what is usual, and other money cannot be compared.
  assert.equal(unlike([usual[0], usual[1], need("decision:9", "4,860 euros")] as Need[]).size, 0);
  assert.equal(unlike([...usual, need("decision:9", "$4,860")]).size, 0);
  assert.equal(unlike(["a", "b", "c", "d"].map((x) => need(x))).size, 0);
});

test("three or more questions of one kind stand in the place of the first, and fewer stay apart", () => {
  const all = [need("a", "", "x"), need("b"), need("c", "", "x"), need("d", "", "y"), need("e", "", "x"), need("f", "", "y")];
  assert.deepEqual(gather(all).map((n) => [n.about, n.each?.map((e) => e.about)]), [["a", ["a", "c", "e"]], ["b", undefined], ["d", undefined], ["f", undefined]]);
});

test("of work that is said to be done, what has something left, no words or nothing to see stands out", () => {
  const work = (about: string, said: string | undefined, made: string[], left: string[] = []): Need => ({ ...need(about, said, "done"), handed_in: { made, evidence: false, left } }) as unknown as Need;
  const good = ["a", "b", "c"].map((x) => work(x, "It is done.", ["document:1"]));
  assert.deepEqual([...unlike([...good, work("d", "All is done.", ["document:2"], ["The last two."]), work("e", undefined, []), work("f", "Done.", [])])], [["d", "left"], ["e", "says_nothing"], ["f", "shows_nothing"]]);
  // One agent among others is new. If most are, that is nothing special.
  const first = (n: Need): Need => ({ ...n, handed_in: { ...n.handed_in, first: true } }) as unknown as Need;
  assert.deepEqual([...unlike([...good, first(work("g", "Done.", ["document:3"]))])], [["g", "first"]]);
  assert.equal(unlike(good.map(first)).size, 0);
  // Where most made nothing, that says nothing about one of them.
  assert.equal(unlike(["a", "b", "c"].map((x) => work(x, "It is done.", []))).size, 0);
});
