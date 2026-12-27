// Changing the drawing of a workflow changes only what it should.
import assert from "node:assert/strict";
import { test } from "node:test";
import { type Step, before, canWaitFor, change, draw, freeId, insertAfter, insertBeside, needsOf, remove, rename, setNeeds, size } from "../src/areas/agents/graph.ts";

const step = (id: string, more: Partial<Step> = {}): Step => ({ id, run: id, ...more });
const says = (steps: Step[]) => Object.fromEntries(steps.map((s, i) => [s.id, needsOf(steps, i)]));

/** The same numbers every time. */
function numbers(seed: number): (below: number) => number {
  let s = seed;
  return (below) => {
    s = (Math.imul(s, 1103515245) + 12345) & 0x7fffffff;
    return (s >> 8) % below;
  };
}
function some(next: (below: number) => number): Step[] {
  const steps: Step[] = [];
  for (let n = next(9); n >= 0; n--) {
    const id = `s${steps.length}`;
    const ids = steps.map((s) => s.id);
    const how = next(3);
    steps.push(step(id, how === 0 ? {} : { needs: how === 1 ? ids.filter(() => next(3) === 0) : [] }));
  }
  if (next(3) === 0) steps.push(step("sweep", { cleanup: true }));
  return steps;
}

test("a list stays a list, with nothing about order written down", () => {
  const list = [step("a"), step("b")];
  assert.deepEqual(insertAfter(list, "a", step("x")), [step("a"), step("x"), step("b")]);
  assert.deepEqual(insertAfter(list, undefined, step("x")), [step("x"), step("a"), step("b")]);
  assert.deepEqual(insertAfter(list, "b", step("x")), [step("a"), step("b"), step("x")]);
  assert.deepEqual(remove(insertAfter(list, "a", step("x")), "x"), list);
});

test("steps side by side join again below", () => {
  const steps = insertBeside([step("a"), step("b"), step("c")], "b", step("x"));
  assert.deepEqual(says(steps), { a: [], b: ["a"], x: ["a"], c: ["b"] });
  assert.deepEqual(says(remove(setNeeds(steps, "c", ["b", "x"]), "b")), { a: [], x: ["a"], c: ["a", "x"] });
});

test("any change keeps every other step waiting for what it waited for", () => {
  for (let seed = 1; seed <= 400; seed++) {
    const next = numbers(seed);
    const steps = some(next);
    const was = says(steps);
    const work = steps.filter((s) => !s.cleanup);
    const one = (work[next(work.length)] as Step).id;
    const added = says(insertAfter(steps, one, step("new")));
    for (const [id, needs] of Object.entries(was)) assert.deepEqual(added[id], id === "sweep" ? needs : needs.map((n) => (n === one ? "new" : n)), `seed ${seed}, ${id}`);
    assert.deepEqual(says(remove(insertAfter(steps, one, step("new")), "new")), was, `seed ${seed}`);
    const left = remove(steps, one);
    for (const s of left) for (const x of before(left, s.id)) assert.ok(before(steps, s.id).has(x), `seed ${seed}: ${s.id} waits for ${x} only now`);
    const other = (work[next(work.length)] as Step).id;
    if (canWaitFor(steps, one, other)) {
      const now = setNeeds(steps, one, [...new Set([...(was[one] ?? []), other])]);
      assert.ok(before(now, one).has(other) && !before(now, one).has(one), `seed ${seed}`);
      // A step may only name steps written above it.
      now.forEach((s, i) => (s.needs ?? []).forEach((n) => assert.ok(now.slice(0, i).some((o) => o.id === n), `seed ${seed}`)));
    }
  }
});

test("nothing is drawn over anything else, and lines go down", () => {
  for (let seed = 1; seed <= 400; seed++) {
    const steps = some(numbers(seed));
    const d = draw(steps);
    assert.equal(d.places.length, steps.length);
    for (const a of d.places) {
      assert.ok(a.x >= -0.01 && a.x + size.width <= d.width + 0.01 && a.y + size.height <= d.height, `seed ${seed}: ${a.id} is outside`);
      for (const b of d.places) if (a !== b && a.y === b.y) assert.ok(Math.abs(a.x - b.x) >= size.width, `seed ${seed}: ${a.id} is over ${b.id}`);
      for (const l of d.lines) {
        if (l.to === a.id || l.from === a.id) continue;
        for (const [x, y] of l.points) assert.ok(y < a.y || y > a.y + size.height || x <= a.x || x >= a.x + size.width, `seed ${seed}: a line is behind ${a.id}`);
      }
    }
    for (const l of d.lines) l.points.slice(1).forEach(([, y], i) => assert.ok(y > (l.points[i]?.[1] ?? 0), `seed ${seed}`));
  }
});

test("a short name changes wherever it is used, and nowhere else", () => {
  const steps = [step("test"), step("test-2", { when: "steps.test.output == 'x' && steps.test-2x", needs: ["test"] }), { id: "tell", act: { op: "x", input: { a: ["{{ steps.test.output.link }}"] } } }];
  const now = rename({ name: "n", steps }, "test", "check");
  assert.deepEqual(now.steps, [
    step("check", { run: "test" }),
    step("test-2", { when: "steps.check.output == 'x' && steps.test-2x", needs: ["check"] }),
    { id: "tell", act: { op: "x", input: { a: ["{{ steps.check.output.link }}"] } } },
  ]);
  assert.equal(freeId(steps, "Test!"), "test-3");
});

test("a step that becomes cleanup leaves the line, and comes back at its end", () => {
  const steps = [step("a"), step("b"), step("c")];
  const swept = change(steps, "b", step("b", { cleanup: true }));
  assert.deepEqual(says(swept), { a: [], c: ["a"], b: [] });
  assert.deepEqual(says(change(swept, "b", step("b"))), { a: [], c: ["a"], b: ["c"] });
});

const asks = (id: string, options = ["Yes", "No"]): Step => ({ id, ask: { question: "Do it?", options } });
const when = (steps: Step[]) => Object.fromEntries(steps.map((s) => [s.id, s.when ?? undefined]));

test("what follows a question happens under one answer, however the two came together", () => {
  const yes = "steps.q.output.answer == 'Yes'";
  assert.deepEqual(when(insertAfter([asks("q")], "q", step("x"))), { q: undefined, x: yes });
  assert.deepEqual(when(insertAfter([step("a"), step("b"), step("c")], "a", asks("q"))), { a: undefined, q: undefined, b: yes, c: undefined });
  assert.deepEqual(when(insertAfter([step("a", { when: "event.data.x" })], undefined, asks("q"))), { q: undefined, a: `${yes} && event.data.x` });
  // Beside it is the other answer, and after both are taken the same one again.
  const two = insertBeside(insertAfter([asks("q")], "q", step("x")), "x", step("y"));
  assert.deepEqual(when(two), { q: undefined, x: yes, y: "steps.q.output.answer == 'No'" });
  assert.equal(when(insertBeside(two, "x", step("z"))).z, yes);
  // Someone's own condition about the answer stays.
  const own = step("x", { when: "steps.q.output.answer != 'No'" });
  assert.deepEqual(insertAfter([asks("q")], "q", own)[1], own);
  // Nobody can answer a question that is gone.
  assert.deepEqual(remove(insertAfter([asks("q")], "q", step("x")), "q"), [step("x", { when: null })]);
});

test("an answer that is typed anew stays the one that leads on, letter by letter", () => {
  let steps = insertAfter([{ ...asks("q"), ask: { question: "Do it?", options: ["Yes", "No"], recommend: "Yes" } }], "q", step("x"));
  for (const first of ["Ye", "Y", undefined, "P", "Pa", "Pay", "Don't stop"]) {
    const q = steps[0] as Step;
    steps = change(steps, "q", { ...q, ask: { question: "Do it?", recommend: q.ask?.recommend ?? null, options: [...(first ? [first] : []), "No"] } });
  }
  assert.equal(steps[0]?.ask?.recommend, "Don't stop");
  assert.equal(steps[1]?.when, `steps.q.output.answer == "Don't stop"`);
});
