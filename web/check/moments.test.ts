// What starts a workflow is chosen in words and written as an event with a condition. Neither may lose the other.
import assert from "node:assert/strict";
import { test } from "node:test";
import { events } from "../src/api/ops.gen.ts";
import { type MomentId, type Shape, readMoment, shapes, writeMoment } from "../src/areas/agents/conditions.ts";

const all = Object.entries(shapes) as [MomentId, Shape][];

test("every choice is an event there is, and reads back as itself", () => {
  for (const [id, shape] of all) {
    assert.ok(shape.event in events, shape.event);
    for (const value of shape.value ? ["", "in progress"] : [""])
      for (const byPerson of [false, true])
        for (const rest of ["", "event.about.type == 'bug' && event.data.x == 1"]) {
          const written = writeMoment({ place: "team:a" }, { id, value, byPerson, rest });
          assert.equal(written.place, "team:a");
          assert.deepEqual(readMoment(written), { id, value, byPerson, rest }, JSON.stringify(written));
        }
  }
});

test("a condition that someone wrote is kept as it is", () => {
  for (const when of ["event.by == 'person' || 'bug' in event.about.new_labels", "(event.about.type == 'bug')", "'a' in event.about.new_labels || 'b' in event.about.new_labels"]) {
    const read = readMoment({ event: "ticket.labelled", when });
    assert.deepEqual(read, { id: "label", value: "", byPerson: false, rest: when });
    if (read) assert.equal(writeMoment({ event: "ticket.labelled", when }, read).when, when);
  }
  // Two labels at once are one that is chosen, and one that is not lost.
  const two = readMoment({ event: "ticket.labelled", when: "'a' in event.about.new_labels && 'b' in event.about.new_labels" });
  assert.deepEqual([two?.value, two?.rest], ["a", "'b' in event.about.new_labels"]);
});

test("a check of the default branch is told from any check", () => {
  const says = (when: string | null) => readMoment({ event: "check.finished", when })?.id;
  assert.equal(says("event.data.passed == false && event.about.on_default_branch"), "main-fails");
  assert.equal(says("event.data.passed == false"), "check-fails");
  assert.equal(says(null), undefined);
});
