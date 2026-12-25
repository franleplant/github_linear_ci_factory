// The check finds what it says it finds.
import assert from "node:assert/strict";
import { test } from "node:test";
import { byShape } from "../src/sentences.ts";
import { check, checkStyle, edited, reaching, sentences, wordsIn } from "./text.ts";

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

test("a time or a number written past text.ts is found", () => {
  for (const code of ["new Intl.DateTimeFormat(undefined, {}).format(at)", "new Date().toLocaleString()", "new Date().toISOString().slice(0, 10)"]) assert.equal(wrong(code), 1, code);
  for (const code of ["moment(at, {})", "new Date(at).toISOString()", "Intl.DateTimeFormat().resolvedOptions().timeZone"]) assert.equal(wrong(code), 0, code);
});

test("every form of a plural is given to translators", () => {
  assert.deepEqual(check('plural(n, { one: "{n} ticket", other: "{n} tickets" })', "a.ts").texts, ["{n} ticket", "{n} tickets"]);
});

test("a form that replaces something says what it edits", () => {
  const form = (rest: string) => check(`const a = <FormButton op="teams.change" ${rest} />;`, "a.tsx").problems.length;
  assert.equal(form(""), 1);
  assert.equal(form('editing="team:core"'), 0);
  assert.equal(check('const a = <FormButton op="teams.create" />;', "a.tsx").problems.length, 0);
});

test("what a form edits is found", () => {
  assert.deepEqual(edited('<A editing="organization" b /> <A editing={x && `template:${x.id}`} /> <A editing={place.scope} op="a.b" />'), ["organization", "template:"]);
});

test("words we do not use are found", () => {
  for (const text of ["Close issue", "Open a PR", "Pipeline failed", "Saved successfully", "Oops, try again", "Invalid title", "Saving…"]) assert.equal(wordsIn(text).length, 1, text);
  assert.deepEqual(wordsIn("Open a pull request for this ticket."), []);
  for (const text of ["Write registry.npmjs.org in full.", "It belongs to `org` or repo:….", "Nothing is at acme/repo."]) assert.deepEqual(wordsIn(text), [], text);
  assert.equal(wordsIn("See example.com: this repo is closed.").length, 1);
  assert.deepEqual(wordsIn("A branch is written refs/heads/… in full."), []);
});

test("what people may type to find something can be the words of other tools", () => {
  assert.deepEqual(check(`const a = { name: t("New ticket"), also: t("issue bug") };`, "a.ts"), { problems: [], texts: ["New ticket", "issue bug"] });
  assert.equal(check(`const a = { name: t("New issue"), also: t("bug") };`, "a.ts").problems.length, 1);
});

test("styles that break from right to left, or leave the visual language, are found", () => {
  for (const css of [".a { margin-left: 4px; }", ".a { left: 0; }", ".a { text-align: right; }", ".a { padding: 1px 2px 1px 4px; }", ".a { color: #123456; }", ".a { font-size: 13px; }"])
    assert.equal(checkStyle(css, "a.css").length, 1, css);
  for (const css of [".a { margin-inline-start: 4px; }", ".a { padding: 1px 2px 3px 2px; }", ".a { color: var(--muted); }", ".left { inset-inline: 0; }"])
    assert.deepEqual(checkStyle(css, "a.css"), [], css);
});

test("refusals are found in the server's code, with what they fill in", () => {
  const rust = `
    // Fault::conflict("A comment is not said to anyone.")
    Err(Fault::conflict(format!("{} holds this ticket now. Pick {other}.", h.holder)))
    Err(Fault::not_found("such ticket"))
    Err(Fault::invalid("A long sentence \\
        over two lines."))
    tx.get("ticket", id);`;
  assert.deepEqual(sentences(rust), ["{0} holds this ticket now. Pick {1}.", "such ticket", "A long sentence over two lines."]);
});

test("a refusal is translated by its shape, with names left alone and known parts translated", () => {
  const catalog = {
    "{0} holds this ticket now. Pick {1}.": "Ahora {1} es mejor: este lo tiene {0}.",
    "There is no {0} here.": "Aquí no hay {0}.",
    "such ticket": "ese ticket",
    "Sign in to do this.": "Entra para hacer esto.",
  };
  assert.equal(byShape(catalog, "Ada (night) holds this ticket now. Pick another."), "Ahora another es mejor: este lo tiene Ada (night).");
  assert.equal(byShape(catalog, "There is no such ticket here."), "Aquí no hay ese ticket.");
  assert.equal(byShape(catalog, "Sign in to do this."), "Entra para hacer esto.");
  assert.equal(byShape(catalog, "Nobody translated this."), "Nobody translated this.");
});

test("styles of an area that would count in other areas are found", () => {
  const of = (one: string, two: string) =>
    reaching(new Map([["web/src/ui/parts.css", ".page > a, .row { }"], ["web/src/areas/one/one.css", one], ["web/src/areas/two/two.css", two]])).length;
  assert.equal(of(".one { } .one .row { } .row.one, .page:has(.one) { }", ".two { } @media (width < 9px) { .two:hover { } }"), 0);
  assert.equal(of("/* .no { } */ .same { }", ".same > li { }"), 2);
  assert.equal(of(".same { }", ".two .same { }"), 1);
  assert.equal(of(".page .row { }", ""), 1);
  assert.equal(of("summary { }", ""), 1);
  assert.equal(of("@keyframes one { from { } 50% { } to { } }", ""), 0);
});
