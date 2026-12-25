import type { APIRequestContext } from "@playwright/test";
import { expect, look, say, test } from "./film";
import { Agent, open, org, signIn } from "./product";

/** The Core team, and Ada who works in it, whatever ran before. */
async function team(request: APIRequestContext): Promise<{ boss: Agent; ada: Agent }> {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Core", handle: "core" }).catch(() => undefined);
  return { boss, ada: await Agent.join(request, "Ada", "core") };
}

test("a person works from the keyboard, text links itself to the work it names, and a mistake is undone", { tag: "@film" }, async ({ page, request }) => {
  const { boss, ada } = await team(request);
  const retry = await boss.use("tickets_create", { team: "core", title: "Retry a payment that timed out", description: "" });
  await signIn(page);
  await open(page, "tickets");
  await expect(page.getByRole("button", { name: "New ticket" })).toBeVisible();

  await say(page, "Everything here answers to the keyboard. C writes a new ticket.");
  await page.keyboard.press("c");
  await page.getByRole("textbox", { name: "Title" }).fill("Tell customers when we tried again");
  await say(page, "The description names another ticket and a colleague, in plain text.");
  await page.getByRole("textbox", { name: "Description" }).fill(`Wait for #${retry.id} first. @Ada knows the payment code.`);
  await page.keyboard.press("Control+Enter");

  await say(page, "Saved, the ticket's name became a link with its title and state.");
  const reference = page.locator(".said .reference");
  await expect(reference).toContainText("Retry a payment that timed out");
  await expect(reference).toContainText("Not started");
  await say(page, "Ada, an agent, starts on that other ticket. Watch the link.");
  await ada.use("tickets_claim", { ticket: retry.id });
  await expect(reference).toContainText("In progress, Ada");
  await look(page);

  await say(page, "Now a mistake: this ticket is cancelled.");
  await page.getByRole("button", { name: "Cancel ticket" }).click();
  await page.getByRole("textbox", { name: "Why it is not needed" }).fill("Opened the wrong one.");
  await page.getByRole("dialog").getByRole("button", { name: "Cancel ticket" }).click();
  await expect(page.locator(".facts")).toContainText("Cancelled");
  await expect(page.getByRole("status", { name: "Messages" })).toContainText("Ticket cancelled");
  await say(page, "There are 30 seconds to take it back. Z does that.");
  await page.keyboard.press("z");
  await expect(page.locator(".facts")).toContainText("Not started");

  await say(page, "Control and K finds any page, action, or piece of work.");
  await page.keyboard.press("Control+k");
  await page.getByRole("combobox", { name: "Find, do or ask" }).fill("timed out");
  await expect(page.getByRole("option", { name: /Retry a payment/ }).first()).toBeVisible();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { name: "Retry a payment that timed out" })).toBeVisible();

  await say(page, "And the question mark lists every key that works on this page.");
  await page.keyboard.press("?");
  await expect(page.getByRole("dialog", { name: "Keyboard shortcuts" })).toBeVisible();
  await page.screenshot({ path: "../evidence-out/shortcuts.png" });
  await page.keyboard.press("Escape");
});

test("a permanent address leads to its object, also through signing in", async ({ page, request }) => {
  const { boss } = await team(request);
  const ticket = await boss.use("tickets_create", { team: "core", title: "Has an address", description: "" });
  await signIn(page, `at/ticket:${ticket.id}`);
  await expect(page.getByRole("heading", { name: "Has an address" })).toBeVisible();
  // What the page copies is that same address.
  await page.keyboard.press("y");
  await expect(page.getByRole("status", { name: "Messages" })).toContainText("Link copied");
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(`${new URL(page.url()).origin}/${org}/at/ticket:${ticket.id}`);
  // Pasted into text, it becomes a link that shows the title.
  const other = await boss.use("tickets_create", { team: "core", title: "Mentions it", description: `See ${new URL(page.url()).origin}/${org}/at/ticket:${ticket.id}` });
  await open(page, `at/ticket:${other.id}`);
  await expect(page.locator(".said .reference")).toContainText("Has an address");
  // Also one that leads to a part of it, such as a comment, and it still leads there.
  const third = await boss.use("tickets_create", { team: "core", title: "Mentions a part", description: `See ${new URL(page.url()).origin}/${org}/at/ticket:${ticket.id}#some-part` });
  await open(page, `at/ticket:${third.id}`);
  await expect(page.locator(".said .reference")).toContainText("Has an address");
  await expect(page.locator(".said .reference")).toHaveAttribute("href", /#some-part$/);

  for (const path of ["at/ticket:zzzzz", "at/nothing:1", "no-such-page"]) {
    await open(page, path);
    await expect(page.getByText("Not here")).toBeVisible();
  }
});

test("what a page offers to an agent works as copied", async ({ page, request }) => {
  const { boss } = await team(request);
  const ticket = await boss.use("tickets_create", { team: "core", title: "Read by an agent", description: "" });
  await signIn(page);
  await open(page, `at/ticket:${ticket.id}`);
  await expect(page.getByRole("heading", { name: "Read by an agent" })).toBeVisible();
  const copy = async (name: string) => {
    await page.keyboard.press("Control+k");
    await page.getByRole("combobox", { name: "Find, do or ask" }).fill("for an agent");
    await page.keyboard.press("Enter");
    await page.getByRole("button", { name, exact: true }).click();
    const text = await page.evaluate(() => navigator.clipboard.readText());
    await page.keyboard.press("Escape");
    return JSON.parse(text).params;
  };
  const read = await copy("Copy request Ticket");
  expect((await boss.use(read.name, read.arguments)).ticket.title).toBe("Read by an agent");
  const act = await copy("Copy request Take ticket");
  await boss.use(act.name, act.arguments);
  await expect(page.locator(".facts")).toContainText("In progress");
});

test("a lost reply does not do the work twice, and the page says when it is not current", async ({ page, request }) => {
  await team(request);
  await signIn(page);
  await open(page, "tickets/open");
  let lost = 0;
  await page.route("**/tickets.create", async (route) => {
    // The server does the work, and its first two answers never arrive.
    await route.fetch();
    if (++lost <= 2) await route.abort();
    else await route.continue();
  });
  await expect(page.getByRole("button", { name: "New ticket" })).toBeVisible();
  const title = `Only once ${Date.now()}`;
  await page.keyboard.press("c");
  await page.getByRole("textbox", { name: "Title" }).fill(title);
  await page.getByRole("button", { name: "Create ticket" }).click();
  await expect(page.getByRole("heading", { name: title })).toBeVisible();
  expect(lost).toBe(3);
  await open(page, "tickets/open");
  await expect(page.locator(".row", { hasText: title })).toHaveCount(1);

  await page.context().setOffline(true);
  await expect(page.getByText("Not connected.")).toBeVisible();
  await page.context().setOffline(false);
  await expect(page.getByText("Not connected.")).toBeHidden({ timeout: 15_000 });
});

test("the theme, and shortcuts of one letter, can be chosen", async ({ page, request }) => {
  await team(request);
  await signIn(page);
  const background = () => page.evaluate(() => getComputedStyle(document.body).backgroundColor);
  const before = await background();
  await page.getByRole("button", { name: /Sam/ }).click();
  await page.getByRole("menuitem", { name: "Appearance and language" }).click();
  await page.getByRole("radio", { name: "Dark" }).check();
  expect(await background()).not.toBe(before);
  await page.keyboard.press("Escape");
  await page.reload();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await expect(page.locator("#main h1")).toBeVisible();

  await page.keyboard.press("?");
  await page.getByRole("checkbox", { name: "Use shortcuts of a single letter" }).uncheck();
  await page.keyboard.press("Escape");
  await page.keyboard.press("c");
  await page.waitForTimeout(300);
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await page.keyboard.press("Control+k");
  await expect(page.getByRole("dialog", { name: "Command menu" })).toBeVisible();
});

test("two edit one ticket at once, and nobody's change disappears", { tag: "@film" }, async ({ page, request }) => {
  const { boss, ada } = await team(request);
  const made = await boss.use("tickets_create", { team: "core", title: "Speed up the search", description: "It takes three seconds." });
  const ticket = made.ticket?.id ?? made.id;
  const now = async () => (await boss.use("tickets_get", { ticket })).ticket;
  await signIn(page);
  await open(page, `at/ticket:${ticket}`);
  await say(page, "Sam starts to edit a ticket.");
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  const title = page.getByRole("textbox", { name: "Title" });
  const description = page.getByRole("textbox", { name: "Description" });
  await title.fill("Speed up the search page");

  await say(page, "Meanwhile Ada, an agent, changes the description of the same ticket.");
  await ada.use("tickets_update", { ticket, description: "It takes three seconds. The index is missing." });
  await expect(description).toHaveValue("It takes three seconds. The index is missing.");
  await look(page);
  await say(page, "Ada's text appeared in Sam's form, and Sam's title is still there.");
  await expect(title).toHaveValue("Speed up the search page");

  await say(page, "Now both change the same text.");
  await description.fill("It takes three seconds on a phone.");
  await ada.use("tickets_update", { ticket, description: "The index is missing. I am adding it." });
  const alert = page.getByRole("alert");
  await expect(alert).toContainText("Someone else changed this too");
  await expect(alert).toContainText("I am adding it.");
  await expect(alert.getByRole("button", { name: /Use theirs/ })).toBeInViewport({ ratio: 1 });
  await expect(page.getByRole("dialog").getByRole("button", { name: "Save", exact: true })).toBeDisabled();
  await page.screenshot({ path: "../evidence-out/two-edits.png" });
  await say(page, "Sam sees both, and chooses. Nothing is overwritten in silence.");
  await alert.getByRole("button", { name: /Use theirs/ }).click();
  await expect(description).toHaveValue("The index is missing. I am adding it.");
  await page.getByRole("dialog").getByRole("button", { name: "Save", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Speed up the search page" })).toBeVisible();
  await expect.poll(now).toMatchObject({ title: "Speed up the search page", description: "The index is missing. I am adding it." });

  await say(page, "Sam's title and Ada's description are both saved.");
});

test("a change the page had not heard of is not overwritten by saving", async ({ page, request }) => {
  const { boss, ada } = await team(request);
  const made = await boss.use("tickets_create", { team: "core", title: "Speed up the search", description: "It takes three seconds." });
  const ticket = made.ticket?.id ?? made.id;
  const now = async () => (await boss.use("tickets_get", { ticket })).ticket;
  await page.route("**/follow?*", (r) => r.abort());
  await signIn(page);
  await open(page, `at/ticket:${ticket}`);
  const description = page.getByRole("textbox", { name: "Description" });
  const alert = page.getByRole("alert");

  // To another field: brought in, and saved together.
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await page.getByRole("textbox", { name: "Title" }).fill("Speed up every search");
  await ada.use("tickets_update", { ticket, description: "Added the index." });
  await page.getByRole("dialog").getByRole("button", { name: "Save", exact: true }).click();
  // The form is gone before the server has answered.
  await expect.poll(now).toMatchObject({ title: "Speed up every search", description: "Added the index." });
  await expect(page.getByRole("dialog")).toBeHidden();

  // To the same field: asked about.
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await description.fill("Mine");
  await ada.use("tickets_update", { ticket, description: "Theirs" });
  // The rest of the page is slow, so the question is there before all of it is read again.
  await page.route(/\/api\/\w+\/(?!tickets\.(get|update)$|follow)/, async (r) => {
    await new Promise((done) => setTimeout(done, 1_000));
    await r.fallback();
  });
  await page.getByRole("dialog").getByRole("button", { name: "Save", exact: true }).click();
  await expect(alert).toContainText("Theirs");
  expect((await now()).description).toBe("Theirs");
  await alert.getByRole("button", { name: /Keep mine/ }).click();
  // Nothing is saved until the person says so again.
  await page.waitForTimeout(1_500);
  expect((await now()).description).toBe("Theirs");
  await page.getByRole("dialog").getByRole("button", { name: "Save", exact: true }).click();
  await expect.poll(async () => (await now()).description).toBe("Mine");
  await expect(page.getByRole("dialog")).toBeHidden();
});

test("a change that arrives while a part of the page is still being read is shown in it too", async ({ page, request }) => {
  const { boss, ada } = await team(request);
  const made = await boss.use("tickets_create", { team: "core", title: "Order paper", description: "" });
  const ticket = made.ticket?.id ?? made.id;
  await signIn(page);
  // The first answer is from before the change, and comes after the news of it.
  let changed: () => void = () => undefined;
  const change = new Promise<void>((r) => (changed = r));
  let first = true;
  await page.route("**/tickets.history*", async (r) => {
    if (!first) return r.continue();
    first = false;
    const old = await r.fetch();
    await change;
    await r.fulfill({ response: old });
  });
  await open(page, `at/ticket:${ticket}`);
  await expect(page.getByRole("heading", { name: "Order paper", exact: true })).toBeVisible();
  await expect.poll(() => first).toBe(false);
  await ada.use("tickets_update", { ticket, title: "Order paper, A4" });
  await expect(page.getByRole("heading", { name: "Order paper, A4" })).toBeVisible();
  changed();
  await expect(page.getByRole("listitem").filter({ hasText: "edited the" })).toBeVisible();
});

test("what someone selected in a text stays selected while others change the page", async ({ page, request }) => {
  const { boss } = await team(request);
  const ticket = await boss.use("tickets_create", { team: "core", title: "Read me slowly", description: "Copy this sentence, for #none-such and [a page](https://example.com)." });
  await signIn(page);
  await open(page, `tickets/t/${ticket.id}`);
  const text = page.locator(".said p").first();
  await expect(text).toContainText("Copy this sentence");
  await expect(page.locator('#main [data-state="loading"]')).toHaveCount(0);
  await text.selectText();
  const selected = () => page.evaluate(() => getSelection()?.toString());
  expect(await selected()).toContain("Copy this sentence");
  await boss.use("tickets_update", { ticket: ticket.id, title: "Read me quickly" });
  await expect(page.getByRole("heading", { level: 1 })).toContainText("Read me quickly");
  expect(await selected()).toContain("Copy this sentence");
});

test("what cannot be undone says so, and what it does, before it is confirmed", async ({ page, request }) => {
  const { boss } = await team(request);
  const made = await boss.use("tickets_create", { team: "core", title: "Release checks" });
  const template = await boss.use("templates_save_ticket", { ticket: made.ticket?.id ?? made.id, name: "Release" });
  const left = async () => (await boss.use("templates_list", { team: "core" })).items.map((x: { id: string }) => x.id);
  await signIn(page);
  await open(page, `at/template:${template.id}`);
  const ask = page.getByRole("alertdialog", { name: "Remove template" });

  // From the button, the safe answer has focus, so Enter keeps it.
  await page.getByRole("button", { name: "Remove template" }).click();
  await expect(ask).toContainText("This cannot be undone.");
  await expect(ask).toContainText("Tickets created from it stay.");
  await expect(ask.getByRole("button", { name: "Keep things as they are" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(ask).toBeHidden();
  expect(await left()).toContain(template.id);

  // The command menu asks the same.
  await page.keyboard.press("Control+k");
  await page.getByRole("combobox").fill("Remove template");
  await page.keyboard.press("Enter");
  await expect(ask).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(ask).toBeHidden();
  expect(await left()).toContain(template.id);

  await page.getByRole("button", { name: "Remove template" }).click();
  await ask.getByRole("button", { name: "Remove template" }).click();
  await expect(page).toHaveURL(/\/tickets\/core\/templates$/);
  expect(await left()).not.toContain(template.id);
});

test("forms in every area keep what others change, also where only the server can notice", async ({ page, request }) => {
  const { boss } = await team(request);
  await boss.use("access_create_team", { handle: "crew", name: "Crew" });
  await signIn(page);
  await open(page, "members/t/crew");
  await page.getByRole("button", { name: "Change team" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("textbox", { name: "Name" }).fill("Night crew");
  await boss.use("access_change_team", { team: "crew", name: "Day crew" });
  await expect(dialog.getByRole("alert")).toContainText("Day crew");
  await dialog.getByRole("button", { name: /Keep mine/ }).click();
  await dialog.getByRole("button", { name: "Change team" }).click();
  await expect(page.getByRole("heading", { name: "Night crew" })).toBeVisible();

  // The tickets of a template are no plain fields, so their change is not shown but said.
  const made = await boss.use("tickets_create", { team: "core", title: "Tag the release" });
  const template = await boss.use("templates_save_ticket", { ticket: made.ticket?.id ?? made.id, name: "Release" });
  const now = async () => boss.use("templates_get", { template: template.id });
  await open(page, `at/template:${template.id}`);
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await page.getByRole("textbox", { name: "What it is for" }).fill("Every month");
  const { id: _, ...before } = await now();
  await boss.use("templates_save", { template: template.id, team: "core", name: "Release", changes: [...before.changes, { create: { title: "Write the notes" } }] });
  await page.getByRole("button", { name: "Save template" }).click();
  await expect(page.getByRole("alert")).toContainText("Someone else changed this while you were editing");
  await expect(page.getByRole("textbox", { name: "What it is for" })).toHaveValue("Every month");
  expect((await now()).changes).toHaveLength(2);
  await page.getByRole("button", { name: "Save template" }).click();
  await expect(page.getByRole("textbox", { name: "What it is for" })).toBeHidden();
  expect(await now()).toMatchObject({ about: "Every month" });
  expect((await now()).changes).toHaveLength(1);
});

test.describe("as people find it", () => {
  test.use({ full: false });
  test("pages that are opened now and then wait behind More, for the mouse and the keyboard", async ({ page, request }) => {
    await team(request);
    await signIn(page);
    await open(page, "tickets/core/open");
    const tabs = page.getByRole("navigation", { name: "Which tickets" });
    const more = tabs.getByRole("button", { name: "More" });
    await expect(tabs.getByRole("link", { name: "Open" })).toBeVisible();
    await expect(tabs.getByRole("link", { name: "Templates" })).toBeHidden();
    await more.click();
    await tabs.getByRole("link", { name: "Templates" }).click();
    // The one that is open is a tab like the others.
    await expect(tabs.getByRole("link", { name: "Templates" })).toHaveAttribute("aria-current", "page");
    await expect(tabs.getByRole("link", { name: "Repeating" })).toBeHidden();
    await more.focus();
    await page.keyboard.press("Enter");
    await expect(tabs.getByRole("link", { name: "Repeating" })).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(more).toBeFocused();
    await expect(tabs.getByRole("link", { name: "Repeating" })).toBeHidden();
  });
});

test("times and days are those of whoever looks, in their own time zone", async ({ browser, request }) => {
  const { boss } = await team(request);
  const ticket = await boss.use("tickets_create", { team: "core", title: "Due on the longest day", due: "2030-12-21" });
  // Late in the evening in Buenos Aires it is the next day in Greenwich, and in Kiritimati for long already.
  const now = Date.UTC(2030, 11, 22, 1, 30);
  for (const [timezoneId, zone, late] of [
    ["America/Argentina/Buenos_Aires", "GMT-3", false],
    ["UTC", "UTC", true],
    ["Pacific/Kiritimati", "GMT+14", true],
  ] as const) {
    const context = await browser.newContext({ timezoneId, locale: "en-US" });
    const page = await context.newPage();
    await signIn(page);
    await page.clock.setFixedTime(now);
    await open(page, "tickets/core/open");
    const row = page.getByRole("listitem").filter({ has: page.getByRole("link", { name: "Due on the longest day" }) });
    // The day itself is the same one everywhere. Only whether it is over differs.
    const due = row.getByText("Due Dec 21");
    await expect(due, timezoneId).toBeVisible();
    await expect(due.and(page.locator('[data-tone="bad"]')), timezoneId).toHaveCount(late ? 1 : 0);
    await open(page, `at/ticket:${ticket.id}`);
    await expect(page.getByRole("heading", { name: "Due on the longest day" })).toBeVisible();
    await expect(page.locator("#main time[title]").first(), timezoneId).toHaveAttribute("title", new RegExp(`${zone.replace("+", "\\+")}$`));
    await context.close();
  }
});

test("access given by mistake is taken back at once", async ({ page, request }) => {
  const { boss, ada } = await team(request);
  await boss.use("access_create_team", { name: "Annex", handle: "annex" });
  const inside = async (): Promise<string[]> => (await boss.use("access_team", { team: "annex" })).members;
  const level = async () => (await boss.use("access_place", { place: "team:annex" })).given.find((g: { subject: { member?: string } }) => g.subject.member === ada.id)?.level;
  await signIn(page);
  await open(page, "members/t/annex");
  const said = page.getByRole("status", { name: "Messages" });

  await page.getByRole("combobox", { name: "Add someone" }).fill("Ada");
  await page.getByRole("option", { name: /^Ada/ }).first().click();
  await expect(said).toContainText("is in the team now");
  expect(await inside()).toHaveLength(2);
  await said.getByRole("button", { name: /^Undo/ }).click();
  await expect.poll(inside).toHaveLength(1);

  await boss.use("access_give", { place: "team:annex", to: { member: ada.id }, level: "read" });
  await page.getByRole("combobox", { name: "Access of Ada" }).selectOption("Manage");
  await expect(said).toContainText("Ada now has: Manage");
  expect(await level()).toBe("manage");
  await said.getByRole("button", { name: /^Undo/ }).last().click();
  await expect.poll(level).toBe("read");
});

test("whoever opens another page with the keyboard is told its title", async ({ page, request }) => {
  const { boss } = await team(request);
  const ticket = await boss.use("tickets_create", { team: "core", title: "Read me out" });
  await signIn(page);
  await open(page, "tickets/core/open");
  const heading = (name: string) => page.getByRole("heading", { level: 1, name });
  await expect(heading("Tickets")).toBeVisible();
  // From a list, the title is there only once the ticket was fetched.
  const row = page.getByRole("link", { name: "Read me out" }).first();
  await row.focus();
  await page.keyboard.press("Enter");
  await expect(heading("Read me out")).toBeFocused();
  // From the menu, which stays.
  await page.getByRole("navigation", { name: "Main screens" }).filter({ visible: true }).getByRole("link", { name: "Talk" }).focus();
  await page.keyboard.press("Enter");
  await expect(page.locator("h1").first()).toBeFocused();
  // A tab keeps the focus, so that the next one is one key away.
  await open(page, `tickets/t/${ticket.id}`);
  await open(page, "tickets/core/open");
  const tab = page.getByRole("navigation", { name: "Which tickets" }).getByRole("link", { name: "Ready" });
  await tab.focus();
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/core\/ready/);
  await expect(tab).toBeFocused();
});
