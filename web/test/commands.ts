// Compares the commands the web app shows with the ones the command line program writes, which
// arrive on standard input from `cargo xtask commands`.
import { deepStrictEqual } from "node:assert";
import { readFileSync } from "node:fs";
import { asCommand } from "../src/api/command.ts";
import { type OpName, ops } from "../src/api/ops.gen.ts";

const expected = JSON.parse(readFileSync(0, "utf8")) as { op: OpName; input: object; command: string }[];
for (const e of expected) deepStrictEqual(asCommand(e.op, ops[e.op].fields, e.input), e.command, JSON.stringify(e));
if (expected.length < 100) throw new Error("too few commands to compare");
console.log(`${expected.length} commands are the same on screen and in the terminal.`);
