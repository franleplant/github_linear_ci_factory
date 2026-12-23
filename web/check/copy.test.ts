// Several people write in one document at once, each in their own copy (PLAN-11). The server here is
// a stand-in with its one rule: an edit to an older text is refused. The real one is held to the
// same in crates/sim/tests/documents.rs, and both together in web/e2e/work-documents.spec.ts.
import assert from "node:assert/strict";
import { test } from "node:test";
import { ChangeSet, Text } from "@codemirror/state";
import { Copy, type Put, fromServer, toServer } from "../src/areas/documents/copy.ts";

class Server {
  edits: Put[][] = [];
  text: string[];
  constructor(text: string) {
    this.text = [...text];
  }
  type(version: number, puts: Put[]): number | undefined {
    if (version !== this.edits.length) return undefined;
    let end = -1;
    for (const p of puts) {
      assert.ok(p.at > end && p.at + p.remove <= this.text.length, "places are in order, apart, and inside the text");
      end = p.at + p.remove;
    }
    for (const p of [...puts].reverse()) this.text.splice(p.at, p.remove, ...p.insert);
    this.edits.push(puts);
    return this.edits.length;
  }
}
/** The same numbers every time, so a failure can be run again. */
const numbers = (seed: number) => (below: number) => {
  seed = (Math.imul(seed, 1103515245) + 12345) & 0x7fffffff;
  return (seed >> 8) % below;
};
const words = ["a", "é", "😀", "\n", "אב", "xy", "👩‍🚀 "];

/** Writes at random with three copies, and gives what is wrong in the end, if anything. */
function run(seed: number, make = (text: string) => new Copy(0, text)): string | undefined {
  const pick = numbers(seed);
  const start = "One 😀 two\nthree";
  const server = new Server(start);
  const all = [0, 1, 2].map((who) => ({ who, copy: make(start), text: Text.of(start.split("\n")), sent: undefined as ReturnType<Copy["take"]> }));
  type One = (typeof all)[number];
  const typed = (one: One) => {
    // Whole characters only, as an editor does.
    const chars = [...one.text.toString()];
    const from = pick(chars.length + 1);
    const to = Math.min(chars.length, from + (pick(3) === 0 ? pick(6) : 0));
    const length = (n: number) => chars.slice(0, n).join("").length;
    const insert = words[pick(words.length)] ?? "";
    const changes = ChangeSet.of({ from: length(from), to: length(to), insert: Text.of(insert.split("\n")) }, one.text.length);
    one.copy.type(changes);
    one.text = changes.apply(one.text);
  };
  const takeIn = (one: One) => {
    while (one.copy.version < server.edits.length) one.text = one.copy.receive(server.edits[one.copy.version] ?? []).apply(one.text);
  };
  const send = (one: One) => {
    one.sent ??= one.copy.take();
  };
  const arrive = (one: One) => {
    if (!one.sent) return;
    const version = server.type(one.sent.version, one.sent.puts);
    one.sent = undefined;
    if (version !== undefined) return one.copy.landed(version);
    one.copy.refused();
    takeIn(one);
  };
  for (let n = 0; n < 60; n++) {
    const one = all[pick(3)] as One;
    const what = pick(6);
    if (what < 3) typed(one);
    else if (what === 3) send(one);
    else if (what === 4) arrive(one);
    else if (!one.sent) takeIn(one);
  }
  for (let round = 0; round < 8; round++)
    for (const one of all) {
      send(one);
      arrive(one);
      if (!one.sent) takeIn(one);
    }
  for (const one of all) {
    if (one.copy.waits) return `${one.who} still has something to send`;
    if (one.text.toString() !== server.text.join("")) return `${one.who} has another text than the server`;
    if (one.copy.base.toString() !== server.text.join("")) return `${one.who} is wrong about what the server has`;
  }
  return undefined;
}

test("whatever is typed at once, every copy ends up the same", () => {
  for (let seed = 1; seed <= 1500; seed++) assert.equal(run(seed), undefined, `seed ${seed}`);
});

test("the check notices a copy that shows something else", () => {
  class Careless extends Copy {
    override receive(puts: Put[]): ChangeSet {
      // Knows of the edit and does not show it.
      return ChangeSet.empty(super.receive(puts).length);
    }
  }
  const wrong = Array.from({ length: 100 }, (_, seed) => {
    try {
      return run(seed + 1, (text) => new Careless(0, text));
    } catch (e) {
      return String(e);
    }
  });
  assert.ok(wrong.some((w) => w !== undefined));
});

test("nothing that was typed is lost when nobody takes anything out", () => {
  const server = new Server("");
  const [a, b] = [new Copy(0, ""), new Copy(0, "")];
  a.type(ChangeSet.of({ from: 0, insert: "Ada" }, 0));
  b.type(ChangeSet.of({ from: 0, insert: "Bo" }, 0));
  const [first, second] = [a.take(), b.take()];
  a.landed(server.type(first?.version ?? 0, first?.puts ?? []) ?? 0);
  assert.equal(server.type(second?.version ?? 0, second?.puts ?? []), undefined);
  b.refused();
  // Typed while the first was on its way.
  b.type(ChangeSet.of({ from: 2, insert: "!" }, 2));
  b.receive(server.edits[0] ?? []);
  const again = b.take();
  b.landed(server.type(again?.version ?? 0, again?.puts ?? []) ?? 0);
  assert.equal(server.text.join(""), "AdaBo!");
});

test("places are counted as the server counts them", () => {
  const text = "a😀é👩‍🚀b";
  const each = [...text].map((_, n) => n);
  const here = fromServer(text, each);
  assert.deepEqual(toServer(text, here), each);
  assert.equal(here[2], 3);
  const copy = new Copy(0, "a😀b");
  copy.type(ChangeSet.of({ from: 0, insert: "😀" }, 4));
  assert.equal(copy.place(2, 1), 5);
});
