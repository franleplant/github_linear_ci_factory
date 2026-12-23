// The check finds what it says it finds.
import assert from "node:assert/strict";
import { test } from "node:test";
import { check, checkStyle, wordsIn } from "./text.ts";

const wrong = (code: string) => check(code, "a.tsx").problems.length;

test("text that skips translation is found wherever it can be shown", () => {
  for (const code of [
    "<p>Not translated</p>",
    '<p>{ready ? "Ready now" : t("Later")}</p>',
    '<p>{ready && "Ready now"}</p>',
    "<p>{`Held by ${name} now`}</p>",
    '<input aria-label="Find" />',
    '<Page title="Tickets" />',
    '<Notice title={ok ? "Good" : t("Bad")} />',
    'toast({ text: "Link copied" })',
    "t(`Held by ${name}`)",
  ])
    assert.equal(wrong(code), 1, code);
});

test("translated text, names of fields and code are left alone", () => {
  for (const code of [
    '<p>{t("Translated")}</p>',
    '<TextField name="title" label={t("Title")} />',
    '<a className="button primary" href="/tickets">{name}</a>',
    '<Act op="tickets.claim" input={{ ticket: id }} />',
    "<p>{n} · {`${a}/${b}`}</p>",
  ])
    assert.equal(wrong(code), 0, code);
});

test("every form of a plural is given to translators", () => {
  assert.deepEqual(check('plural(n, { one: "{n} ticket", other: "{n} tickets" })', "a.ts").texts, ["{n} ticket", "{n} tickets"]);
});

test("words we do not use are found", () => {
  for (const text of ["Close issue", "Open a PR", "Pipeline failed", "Saved successfully", "Oops, try again", "Invalid title", "Saving…"]) assert.equal(wordsIn(text).length, 1, text);
  assert.deepEqual(wordsIn("Open a pull request for this ticket."), []);
});

test("styles that break from right to left, or leave the visual language, are found", () => {
  for (const css of [".a { margin-left: 4px; }", ".a { left: 0; }", ".a { text-align: right; }", ".a { padding: 1px 2px 1px 4px; }", ".a { color: #123456; }", ".a { font-size: 13px; }"])
    assert.equal(checkStyle(css, "a.css").length, 1, css);
  for (const css of [".a { margin-inline-start: 4px; }", ".a { padding: 1px 2px 3px 2px; }", ".a { color: var(--muted); }", ".left { inset-inline: 0; }"])
    assert.deepEqual(checkStyle(css, "a.css"), [], css);
});
