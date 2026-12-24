import assert from "node:assert/strict";
import { test } from "node:test";
import { fold, pieces, plain } from "../src/areas/workflows/lines.ts";

test("colours become our own, and other terminal commands disappear", () => {
  assert.deepEqual(pieces("\u001b[1;31merror\u001b[0m: \u001b[38;5;12mno\u001b[39m such file\u001b[K"), [
    { text: "error", look: "bad bold" },
    { text: ": ", look: "" },
    { text: "no", look: "" },
    { text: " such file", look: "" },
  ]);
  assert.equal(plain("\u001b]0;title\u0007 10%\r 50%\r100%\r"), "100%");
  assert.equal(plain("cut off\u001b[31"), "cut off");
});

test("a terminal link ends with a bell or with escape and backslash, and neither loses text", () => {
  // A program, such as cargo with colours on, may end a hyperlink with ESC backslash instead of a bell.
  assert.equal(
    plain("Finished \u001b]8;;https://example.com\u0007dev profile\u0007 target(s) in 3.1s"),
    "Finished dev profile target(s) in 3.1s",
  );
  assert.equal(
    plain("Finished \u001b]8;;https://example.com\u001b\\dev profile\u001b]8;;\u001b\\ target(s) in 3.1s"),
    "Finished dev profile target(s) in 3.1s",
  );
  assert.equal(plain("\u001b]8;;https://example.com\u001b\\text\u001b]8;;\u001b\\"), "text");
});

test("a character-set command leaves no letter behind", () => {
  // ESC followed by one of ( ) * + and one letter or digit designates a character set; `tput sgr0` writes it.
  assert.equal(plain("\u001b[32mok\u001b(B\u001b[m done"), "ok done");
  assert.equal(plain("x\u001b)0y"), "xy");
  assert.equal(plain("x\u001b*7y"), "xy");
  assert.equal(plain("x\u001b+H y"), "x y");
});

test("no text is lost, whatever the codes", () => {
  // Every arrangement of up to five of these pieces.
  const some = ["a", "\u001b[32m", "\u001b[0m", "b c", "\u001b[1;2;38;2;1;2;3m"];
  const all = (n: number): string[][] => (n === 0 ? [[]] : all(n - 1).flatMap((r) => [r, ...some.map((s) => [...r, s])]));
  for (const parts of all(5)) assert.equal(plain(parts.join("")), parts.filter((p) => !p.startsWith("\u001b")).join(""));
});

test("marked parts fold, and open by themselves for an error or the line someone was sent to", () => {
  const lines = ["::group::Install", "added 3", "::endgroup::", "run", "##[group]Build", "ok", "error: no"].map((text, i) => ({ n: i + 1, text, error: text.startsWith("error") }));
  const shape = (shown?: number) => fold(lines, shown).map((p) => ("line" in p ? p.line.n : [p.title, p.open, p.lines.map((l) => l.n)]));
  assert.deepEqual(shape(), [["Install", false, [2]], 4, ["Build", true, [6, 7]]]);
  assert.deepEqual(shape(2)[0], ["Install", true, [2]]);
});
