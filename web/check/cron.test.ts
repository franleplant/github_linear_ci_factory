// A schedule is put into words only where the words say the same.
import assert from "node:assert/strict";
import { test } from "node:test";
import { readSchedule } from "../src/areas/workflows/cron.ts";

test("common schedules are read", () => {
  assert.deepEqual(readSchedule("0 9 * * 1-5"), { at: [[9, 0]], days: [1, 2, 3, 4, 5] });
  assert.deepEqual(readSchedule("30 8,17 * * *"), { at: [[8, 30], [17, 30]], days: [0, 1, 2, 3, 4, 5, 6] });
  assert.deepEqual(readSchedule("0 9 1 * *"), { at: [[9, 0]], days: [], monthDay: 1 });
  assert.deepEqual(readSchedule("*/15 * * * *"), { everyMinutes: 15 });
  assert.deepEqual(readSchedule("0 * * * *"), { everyHours: 1 });
  assert.deepEqual(readSchedule("0 */6 * * *"), { everyHours: 6 });
});

test("Sunday has two numbers and is one day", () => {
  assert.deepEqual(readSchedule("0 9 * * 0,7"), { at: [[9, 0]], days: [0] });
  assert.deepEqual(readSchedule("0 9 * * 7"), { at: [[9, 0]], days: [0] });
});

test("what a short sentence cannot say is left as it is", () => {
  for (const s of ["*/7 * * * *", "5 * * * *", "0 9 1 1 *", "0 9 1 * 1", "0 9 * * MO", "0 9-17 * * *", "0 */6 * * 1", "61 9 * * *", "0 9 * *", "0 9 * * * 2027", ""]) assert.equal(readSchedule(s), undefined, s);
});

test("days can be named, as in what the server suggests", () => {
  assert.deepEqual(readSchedule("0 9 * * mon-fri"), readSchedule("0 9 * * 1-5"));
  assert.deepEqual(readSchedule("0 9 * * SAT,sun"), readSchedule("0 9 * * 6,0"));
  assert.equal(readSchedule("0 9 * * someday"), undefined);
});
