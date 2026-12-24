// Keeping what writes dates and numbers changes nothing about what is written.
import assert from "node:assert/strict";
import { test } from "node:test";
import { amount, date, fromNow, listed, pluralOf } from "../src/formats.ts";

const languages = ["en-GB", "en-US", "de", "ar", undefined];
const moments = [0, Date.UTC(2026, 0, 3, 23, 30), Date.UTC(2026, 6, 3, 23, 30)];
const ways: Intl.DateTimeFormatOptions[] = [{ hour: "numeric", minute: "2-digit" }, { month: "short", day: "numeric" }, { dateStyle: "full", timeStyle: "long" }];

test("each date and number is written in its own way, also the second time", () => {
  for (let round = 0; round < 2; round++)
    for (const l of languages) {
      for (const at of moments) for (const how of ways) assert.equal(date(l, how, at), new Intl.DateTimeFormat(l, how).format(at));
      for (const how of [undefined, { style: "percent" as const }, { maximumFractionDigits: 1 }]) assert.equal(amount(l, how).format(1234.567), new Intl.NumberFormat(l, how).format(1234.567));
      assert.equal(fromNow(l).format(-1, "day"), new Intl.RelativeTimeFormat(l, { numeric: "auto" }).format(-1, "day"));
      for (const n of [0, 1, 2, 5]) assert.equal(pluralOf(l, n), new Intl.PluralRules(l).select(n));
    }
  assert.equal(listed("en", ["a", "b", "c"]), "a, b, and c");
});

test("someone who travels with an open page sees the times of where they are", () => {
  const before = process.env.TZ;
  const at = Date.UTC(2026, 6, 3, 12, 0);
  try {
    const seen = ["America/Argentina/Buenos_Aires", "Asia/Tokyo", "Europe/London"].map((zone) => {
      process.env.TZ = zone;
      return date("en-GB", { hour: "numeric", minute: "2-digit" }, at);
    });
    assert.deepEqual(seen, ["9:00", "21:00", "13:00"]);
  } finally {
    if (before === undefined) delete process.env.TZ;
    else process.env.TZ = before;
  }
});
