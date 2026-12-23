import assert from "node:assert/strict";
import { test } from "node:test";
import { lineOf, spot } from "../src/areas/workflows/toml.ts";

test("suggestions know what is being written", () => {
  const at = (text: string) => spot(text);
  assert.deepEqual(at("na"), { table: "", typed: "na", inText: false });
  assert.deepEqual(at('name = "x"\n\n[[steps]]\nid = "a"\nre'), { table: "steps", typed: "re", inText: false });
  assert.deepEqual(at("[["), { table: "[", typed: "", inText: false });
  assert.deepEqual(at('on = [{ event = "branch.'), { table: "on", key: "event", typed: "branch.", inText: true });
  assert.deepEqual(at('on = [{ event = "a" }, { sch'), { table: "on", typed: "sch", inText: false });
  assert.deepEqual(at('on = [\n  { event = "tick'), { table: "on", key: "event", typed: "tick", inText: true });
  assert.deepEqual(at('[may]\nsecrets = ["KEY", "D'), { table: "may", key: "secrets", typed: "D", inText: true });
  assert.deepEqual(at('may = { secrets = ["D'), { table: "may", key: "secrets", typed: "D", inText: true });
  assert.deepEqual(at('[[steps]]\nact = { op = "tickets.cr'), { table: "steps.act", key: "op", typed: "tickets.cr", inText: true });
  assert.deepEqual(at('[[steps]]\nafter = "'), { table: "steps", key: "after", typed: "", inText: true });
  // A table in a table, also when one before it is closed.
  assert.deepEqual(at('[[steps]]\nact = { op = "chat.post", input = { a = { b = 1 }, conversation = "cha'), { table: "steps.act.input", key: "conversation", typed: "cha", inText: true });
  assert.deepEqual(at('[[steps]]\nact = { input = { team = "core" }, op = "tic'), { table: "steps.act", key: "op", typed: "tic", inText: true });
});

test("nothing is suggested inside a command", () => {
  assert.equal(at3('[[steps]]\nrun = """\ncd web\n').inText, true);
  assert.deepEqual(at3('[[steps]]\nrun = """\ncd web\n"""\nch'), { table: "steps", typed: "ch", inText: false });
});
const at3 = (text: string) => spot(text);

test("a mistake is shown at the line it is about", () => {
  const text = 'name = "x"\n[limits]\nminutes = 0\n[[steps]]\nid = "a"\nrun = "true"\n[[steps]]\nid = "b"\nimage = "?"\n';
  assert.equal(lineOf(text, { field: "limits.minutes" }), 3);
  assert.equal(lineOf(text, { step: 0, field: "run" }), 6);
  assert.equal(lineOf(text, { step: 1, field: "image" }), 9);
  assert.equal(lineOf(text, { step: 1, field: "nothing" }), 7);
  assert.equal(lineOf(text, { line: 4, field: "name" }), 4);
});
