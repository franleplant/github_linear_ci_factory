import { createHash, randomBytes } from "node:crypto";
import type { APIRequestContext, Browser, Cookie, Page } from "@playwright/test";
import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { Keys, mail, member, signUp } from "./person";
import { Agent, EMPTY, open, org, signIn, signInToEmpty } from "./product";

/** The team these scripts use, whether or not another script made it before. */
async function core(request: APIRequestContext): Promise<Agent> {
  const sam = Agent.owner(request);
  const teams = await sam.use("access_teams", {});
  if (!teams.items.some((x: { scope: string }) => x.scope === "team:core")) await sam.use("access_create_team", { name: "Core", handle: "core" });
  return sam;
}
const composer = (page: Page, name: string) => page.getByRole("textbox", { name });
/** A message in the conversation itself, and not in a thread beside it. */
const says = (page: Page, text: string) => page.locator(".message:not(.beside *)", { hasText: text });
/** Writes and sends as a person does. */
async function write(page: Page, where: string, text: string): Promise<void> {
  await composer(page, where).fill(text);
  await page.keyboard.press("Enter");
}
const channelOf = (page: Page) => /\/chat\/c\/([^/?]+)/.exec(page.url())?.[1] ?? "";
async function newChannel(page: Page, name: string, purpose: string): Promise<string> {
  await page.getByRole("button", { name: "New channel" }).click();
  await page.getByRole("textbox", { name: "Name" }).fill(name);
  await page.getByRole("textbox", { name: "What it is for" }).fill(purpose);
  await page.getByRole("button", { name: "Create channel" }).click();
  await expect(page.getByRole("heading", { name })).toBeVisible();
  return channelOf(page);
}

test("a team talks, turns talk into work, and decides, with an agent beside them", { tag: "@film" }, async ({ page, request }) => {
  const sam = await core(request);
  const ada = await Agent.join(request, "Ida", "core");
  await signIn(page);
  await page.getByRole("navigation", { name: "Main screens" }).filter({ visible: true }).getByRole("link", { name: "Talk" }).click();
  await say(page, "Sam opens a channel for the work on payments.");
  const channel = await newChannel(page, "payments", "Everything about charging customers");
  await sam.use("chat_add_members", { channel, members: [ada.id] });

  await write(page, "Write to payments", "Two customers were charged twice last night, both after a timeout.");
  await expect(says(page, "charged twice")).toBeVisible();
  await say(page, "Ida, an agent, reads along over MCP and answers. Sam does not reload anything.");
  const found = await ada.use("chat_post", {
    conversation: `channel:${channel}`,
    text: "Found it. The second attempt has no key, so the bank takes it for a new payment:\n\n```ts\n// Same key, same payment\nawait bank.charge({ amount, key: order.id });\n```",
  });
  await expect(says(page, "Found it.")).toBeVisible();
  await look(page);

  await say(page, "Sam reacts, and asks a question in a thread.");
  await says(page, "Found it.").hover();
  await says(page, "Found it.").getByRole("button", { name: "React with 👍" }).click();
  await expect(page.getByRole("button", { name: "👍 1, Sam" })).toHaveAttribute("aria-pressed", "true");
  await says(page, "Found it.").hover();
  await says(page, "Found it.").getByRole("link", { name: "Reply in thread" }).click();
  await write(page, "Reply", "@ida does this happen anywhere else?");
  await ada.use("chat_post", { conversation: `thread:${found.message.id}`, text: "Only here. I read every call to the bank." });
  await expect(page.getByLabel("Thread", { exact: true }).getByText("Only here.")).toBeVisible();
  await look(page);
  await page.getByRole("link", { name: "Close" }).click();
  await expect(page.getByRole("link", { name: "2 replies" })).toBeVisible();

  await say(page, "This has to be fixed, so the message becomes a ticket, with its thread.");
  await says(page, "Found it.").hover();
  await says(page, "Found it.").getByRole("button", { name: "More for this message" }).click();
  await page.getByRole("menuitem", { name: "Make a ticket" }).click();
  await page.getByRole("textbox", { name: "Title" }).fill("Give every payment a key");
  // Other scripts leave teams behind, and the first one is proposed.
  await page.getByRole("dialog").getByLabel("Team").selectOption("Core");
  await page.getByRole("button", { name: "Make ticket" }).click();
  await expect(says(page, "Found it.").getByRole("link", { name: /Give every payment a key/ })).toBeVisible();
  await expect(says(page, "Found it.")).toContainText("Not started");

  await say(page, "Ida claims it. The message shows how the ticket is doing.");
  const { items } = await ada.use("tickets_list", { team: "core" });
  const ticket = items.find((x: { title: string }) => x.title === "Give every payment a key").id;
  const held = await ada.use("tickets_claim", { ticket });
  await expect(says(page, "Found it.")).toContainText("In progress, Ida");
  await look(page);

  await say(page, "The rule itself is worth keeping, so it becomes a document that the team goes on writing.");
  await says(page, "Found it.").hover();
  await says(page, "Found it.").getByRole("button", { name: "More for this message" }).click();
  await page.getByRole("menuitem", { name: "Make a document" }).click();
  await page.getByRole("textbox", { name: "Title" }).fill("How we pay");
  await page.getByRole("button", { name: "Make document" }).click();
  await expect(says(page, "Found it.").getByRole("link", { name: /How we pay/ })).toBeVisible();

  await say(page, "Ida cannot decide everything alone, and asks.");
  await ada.use("decisions_ask", {
    conversation: `channel:${channel}`,
    question: "What do we do about the two double charges?",
    options: [
      { label: "Refund both today", consequence: "Two refunds, and a short note to each customer" },
      { label: "Wait for the bank", consequence: "It may take a week" },
    ],
    recommended: 0,
    about: [`ticket:${ticket}`],
  });
  const decision = page.getByRole("group", { name: "Decision" });
  await expect(decision).toContainText("Waits for an answer");
  await look(page);
  await decision.getByRole("textbox", { name: "Why, or another answer" }).fill("They should not have to ask us");
  await decision.getByRole("button", { name: /Refund both today/ }).click();
  await expect(decision).toContainText("Decided: Refund both today");
  await say(page, "The answer stays with the question. It can be found later, and from the ticket.");
  await ada.use("tickets_finish", { ticket, epoch: (held.ticket ?? held).hold.epoch });
  await expect(says(page, "Found it.")).toContainText("Done");
  await says(page, "Found it.").getByRole("link", { name: /Give every payment a key/ }).first().click();
  await expect(page.getByText("Made from")).toBeVisible();
  await expect(page.getByRole("link", { name: /What do we do about the two double charges/ }).first()).toBeVisible();
  await page.screenshot({ path: "../evidence-out/chat-ticket.png" });
  await say(page, "Talk, ticket and decision are one record, whichever end you start from.");
});

test("nothing is lost, repeated or out of order when the connection drops", { tag: "@film" }, async ({ page, request, context }) => {
  const sam = await core(request);
  const ada = await Agent.join(request, "Kit", "core");
  await signIn(page);
  await open(page, "chat");
  await say(page, "Sam opens a channel, and is about to lose the connection.");
  const channel = await newChannel(page, "on-the-train", "Work from bad connections");
  await sam.use("chat_add_members", { channel, members: [ada.id] });
  await write(page, "Write to on-the-train", "I am on the train, so I may drop out.");
  await expect(says(page, "I may drop out")).toBeVisible();
  await expect(page.locator(".leaving")).toHaveCount(0);
  await say(page, "Now the connection goes.");
  await context.setOffline(true);
  await expect(page.getByText("Not connected.")).toBeVisible();
  await write(page, "Write to on-the-train", "First thought from the tunnel.");
  await write(page, "Write to on-the-train", "And a second one.");
  await expect(page.getByText("Not sent yet.")).toHaveCount(2);
  await say(page, "Sam keeps writing. Both messages say that they are not sent yet.");
  for (const text of ["Meanwhile, the tests are through.", "I also merged the small fix."]) await ada.use("chat_post", { conversation: `channel:${channel}`, text });
  const [first] = (await sam.use("chat_read", { conversation: `channel:${channel}` })).messages;
  await ada.use("chat_react", { message: first.id, emoji: "👋" });
  await say(page, "Kit writes two messages and reacts to one. Sam cannot see that now.");
  await page.screenshot({ path: "../evidence-out/chat-offline.png" });
  await context.setOffline(false);
  await expect(says(page, "the small fix")).toBeVisible({ timeout: 15_000 });
  await expect(page.getByText("Not sent yet.")).toHaveCount(0, { timeout: 15_000 });
  await say(page, "Back online. What Sam missed has arrived, and both messages were sent.");
  const texts = await page.locator(".message .said").allInnerTexts();
  const kept = (await ada.use("chat_read", { conversation: `channel:${channel}` })).messages.map((m: { text: string }) => m.text);
  expect(texts).toEqual(kept);
  expect(kept).toEqual(["I am on the train, so I may drop out.", "Meanwhile, the tests are through.", "I also merged the small fix.", "First thought from the tunnel.", "And a second one."]);
  await expect(page.getByRole("button", { name: "👋 1, Kit" })).toBeVisible();

  // The page closes while offline. The message is still there afterwards, and is sent once.
  await context.setOffline(true);
  await write(page, "Write to on-the-train", "Written just before the battery died.");
  await expect(page.getByText("Not sent yet.")).toBeVisible();
  await say(page, "This time the browser closes before anything is sent.");
  await page.route("**/chat.post", (r) => r.abort());
  await context.setOffline(false);
  await page.reload();
  await expect(page.locator(".leaving")).toContainText("battery died");
  await page.unroute("**/chat.post");
  await expect(page.locator(".leaving")).toHaveCount(0, { timeout: 15_000 });
  await expect(says(page, "battery died")).toHaveCount(1);
  await say(page, "Opened again, the message was still waiting. It is sent once, and every device sees the same.");
  const after = (await ada.use("chat_read", { conversation: `channel:${channel}` })).messages;
  expect(after.filter((m: { text: string }) => m.text.includes("battery"))).toHaveLength(1);

  // One that is refused stays, with the reason, until Sam decides.
  await context.setOffline(true);
  await write(page, "Write to on-the-train", "Too late for this one.");
  await sam.use("chat_archive_channel", { channel, archived: true });
  await say(page, "The last case: while Sam is away, someone archives the channel.");
  await context.setOffline(false);
  await expect(page.locator(".not-sent")).toContainText("archived", { timeout: 15_000 });
  await page.screenshot({ path: "../evidence-out/chat-not-sent.png" });
  await say(page, "The message cannot be sent. It is kept, with the reason and what can be done.");
  await sam.use("chat_archive_channel", { channel, archived: false });
  await page.getByRole("button", { name: "Send again" }).click();
  await expect(page.locator(".leaving")).toHaveCount(0);
  await expect(says(page, "Too late for this one.")).toHaveCount(1);
});

test("someone who was away sees what matters first, and is not disturbed while off", { tag: "@film" }, async ({ page, request }) => {
  const sam = await core(request);
  const lin = await Agent.join(request, "Linnea", "core");
  const ada = await Agent.join(request, "Rui", "core");
  const { id: channel } = await sam.use("chat_create_channel", { name: "release-9", purpose: "Getting version 9 out", members: [lin.id, ada.id] });
  const at = `channel:${channel}`;
  await sam.use("chat_post", { conversation: at, text: "I am away until tomorrow. Please go on without me." });
  await signIn(page);
  await say(page, "Sam was away. Meanwhile the others went on.");
  const post = async (who: Agent, text: string) => (await who.use("chat_post", { conversation: at, text })).message;
  await post(lin, "Morning. Version 9 is branched.");
  for (const n of [1, 2, 3, 4, 5]) await post(ada, `Test round ${n} of 5 passed.`);
  const question = await post(lin, "Should the old address keep working after the release?");
  await ada.use("chat_post", { conversation: `thread:${question.id}`, text: "For a month, I would say." });
  await post(lin, "@sam the release note still needs your name for the new price list.");
  await lin.use("decisions_ask", {
    conversation: at,
    question: "Release on Thursday or on Monday?",
    options: [{ label: "Thursday", consequence: "Support is fully there" }, { label: "Monday", consequence: "Two more days of testing" }],
    ask: [(await sam.use("access_me", {})).id],
  });
  await open(page, "chat");
  await expect(page.getByRole("heading", { name: "Unread" })).toBeVisible();
  await expect(page.getByRole("link", { name: /release-9 \d+ new messages/ })).toBeVisible();
  await say(page, "Everything unread is in one place, by conversation.");
  await page.screenshot({ path: "../evidence-out/chat-unread.png" });
  await page.getByRole("link", { name: /release-9 \d+ new messages/ }).click();
  await expect(page.locator(".new")).toBeVisible();
  await say(page, "In the channel, a line marks where Sam stopped reading.");
  await page.getByRole("link", { name: "Catch up" }).click();
  const list = page.locator(".highlights li");
  await expect(list.first()).toBeVisible();
  await expect(page.locator(".highlights")).toContainText("Mentions you");
  await say(page, "Catch up lists what matters: what Sam was asked, and the decision that waits. Each line is a real message.");
  await list.filter({ hasText: "price list" }).getByRole("button").click();
  await expect(page.locator('.message[data-here="true"]')).toContainText("price list");
  await look(page);
  await say(page, "Rui's five reports in a row can be folded, and muted apart from people.");
  await page.getByRole("link", { name: /3 members/ }).click();
  await page.getByRole("checkbox", { name: "Mute only automation" }).check();
  await expect(page.getByRole("checkbox", { name: "Mute only automation" })).toBeChecked();

  await say(page, "Sam needs an hour without interruptions.");
  await page.getByRole("button", { name: "Set status" }).click();
  await page.getByRole("button", { name: "1 hour" }).click();
  await expect(page.getByText(/On until/)).toBeVisible();
  await page.getByRole("dialog").getByRole("button", { name: "Close" }).first().click();
  const before = (await sam.use("chat_overview", {})).mentions;
  await post(lin, "@sam no hurry with this one.");
  await expect(says(page, "no hurry")).toBeVisible();
  expect((await sam.use("chat_overview", {})).mentions).toBe(before);
  await say(page, "A mention now waits until the hour is over. It is in the channel, and does not call.");
  await page.getByRole("button", { name: "Not disturbed" }).click();
  await page.getByRole("button", { name: "Turn off" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Close" }).first().click();

  await page.getByRole("link", { name: "Search", exact: true }).click();
  await say(page, "Finding what someone said about the old address.");
  await page.getByRole("searchbox", { name: "Words" }).fill("old address");
  await page.getByLabel("From", { exact: true }).selectOption({ label: "Linnea" });
  await expect(page.locator(".excerpt")).toHaveCount(1);
  await page.screenshot({ path: "../evidence-out/chat-search.png" });
  await say(page, "By words, person, place, date, and what is attached.");
});

test("a ticket's discussion is one conversation, on its page and in a channel", { tag: "@film" }, async ({ page, request }) => {
  const sam = await core(request);
  const ada = await Agent.join(request, "Ola", "core");
  const ticket = await sam.use("tickets_create", { team: "core", title: "Receipts in the customer's language", description: "Not only in English.", priority: 1 });
  const { id: channel } = await sam.use("chat_create_channel", { name: "receipts", purpose: "", members: [ada.id] });
  await signIn(page);
  await say(page, "A ticket has its own discussion, on its own page.");
  await open(page, `tickets/t/${ticket.id}`);
  await write(page, "Write a comment", "Which languages do we need first?");
  await expect(says(page, "Which languages")).toBeVisible();
  await say(page, "The team would rather follow it in a channel.");
  await open(page, `chat/c/${channel}?show=details`);
  await page.getByRole("button", { name: "Follow in channel" }).click();
  await page.getByRole("combobox", { name: "Ticket, pull request or run" }).fill(`ticket:${ticket.id}`);
  await page.getByRole("listbox").getByRole("option").first().click();
  await page.getByRole("button", { name: "Follow here" }).click();
  const shown = page.locator(".message").first();
  await expect(shown).toContainText("Receipts in the customer's language");
  await expect(shown.getByRole("link", { name: "1 reply" })).toBeVisible();
  await ada.use("chat_post", { conversation: `ticket:${ticket.id}`, text: "Spanish and Portuguese. That is four out of five customers." });
  await expect(shown.getByRole("link", { name: "2 replies" })).toBeVisible();
  await say(page, "Ola answered on the ticket, and the channel knows. It is the same conversation.");
  await shown.getByRole("link", { name: "2 replies" }).click();
  await expect(says(page, "Spanish and Portuguese")).toBeVisible();
  await say(page, "And it is all on the ticket, where the next person will look.");
});

test("everyone sees who can read a conversation with an agent, and a new sponsor starts a new one", { tag: "@film" }, async ({ page, request }) => {
  const sam = await core(request);
  const { id: dana } = await sam.use("access_add_member", { name: "Dana", kind: "person" });
  const { id: atlas } = await sam.use("access_add_member", { name: "Atlas", kind: "agent", sponsor: { member: dana } });
  await sam.use("access_add_member", { name: "Mika", kind: "person" });
  await signIn(page);
  await page.getByRole("navigation", { name: "Main screens" }).filter({ visible: true }).getByRole("link", { name: "Talk" }).click();
  await say(page, "Sam wants to ask Atlas something. Atlas is an agent, and Dana answers for it.");
  await page.getByRole("button", { name: "New direct message" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("combobox", { name: "People and agents" }).fill("Atlas");
  await page.getByRole("option", { name: "Atlas" }).click();
  await expect(dialog.getByText("Dana answers for Atlas, and can read this.")).toBeVisible();
  await say(page, "Before writing anything, Sam sees that Dana can read it too.");
  await dialog.getByRole("button", { name: "Open" }).click();
  await expect(page.getByText("Dana answers for Atlas, and can read this.")).toBeVisible();
  await write(page, "Write to Atlas", "Which customers did we lose last month?");
  await expect(says(page, "Which customers")).toBeVisible();
  const first = channelOf(page);

  await say(page, "Adding someone starts a new conversation, so they do not see what was said here.");
  await page.getByRole("link", { name: "Details" }).click();
  await page.getByRole("button", { name: "Add someone" }).click();
  await dialog.getByRole("combobox", { name: "People and agents" }).fill("Mika");
  await page.getByRole("option", { name: "Mika" }).click();
  await dialog.getByRole("button", { name: "Open" }).click();
  await expect(page.getByRole("heading", { name: "Mika" })).toBeVisible();
  await expect(says(page, "Which customers")).toHaveCount(0);
  await page.getByRole("navigation", { name: "Direct messages" }).getByRole("link", { name: "Atlas", exact: true }).click();
  await expect(says(page, "Which customers")).toBeVisible();

  await say(page, "Mentioning someone who is not here tells them nothing. Sam can start a new conversation.");
  await write(page, "Write to Atlas", "@mika should know this too.");
  await expect(page.getByText("Mika cannot read this place, so they were not told.")).toBeVisible();
  await page.getByRole("button", { name: "Start a conversation with them" }).click();
  await expect(dialog.getByRole("button", { name: "Remove Mika" })).toBeVisible();
  await dialog.getByRole("button", { name: "Close" }).click();

  await say(page, "Now Sam takes over Atlas from Dana.");
  await sam.use("access_set_sponsor", { agent: atlas });
  await expect(page.getByText("Someone else answers for an agent here now")).toBeVisible();
  await say(page, "What was said stays with those who said it. Atlas cannot read it any more.");
  await page.getByRole("button", { name: "Go on in a new conversation" }).click();
  await expect(page.getByRole("link", { name: "Atlas Ended", exact: true })).toBeVisible();
  await expect(page.getByText("Sam answers for Atlas, and can read this.")).toBeVisible();
  await expect(says(page, "Which customers")).toHaveCount(0);
  expect(channelOf(page)).not.toBe(first);
  await write(page, "Write to Atlas", "Hello again, Atlas.");
  await expect(says(page, "Hello again")).toBeVisible();
});

test("a run asks a person, and goes on with the answer", { tag: "@film" }, async ({ page, request }) => {
  const sam = await core(request);
  const text = `name = "Release"

[[on]]
by_hand = true

[[steps]]
id = "ship"
ask = { question = "Ship version 12 to customers?", options = ["Ship", "Hold"], recommend = "Ship", hours = 24 }
`;
  const { id: workflow } = await sam.use("workflows_save", { place: "team:core", text });
  await sam.use("workflows_turn_on", { workflow });
  await signIn(page);
  await page.getByRole("navigation", { name: "Main screens" }).filter({ visible: true }).getByRole("link", { name: "Talk" }).click();
  await say(page, "A release is running by itself. It gets to a step that a person has to decide.");
  const { id: run } = await sam.use("workflows_start", { workflow });
  await page.getByRole("link", { name: "Decisions" }).click();
  const asked = page.getByRole("group", { name: "Decision" }).filter({ hasText: "Ship version 12 to customers?" });
  await expect(asked).toBeVisible();
  await say(page, "The question reaches Sam in chat, and the run waits. No answer would never count as a yes.");
  expect((await sam.use("runs_get", { run })).run.state).toBe("waiting");
  await asked.getByRole("button", { name: /^Ship/ }).click();
  await expect.poll(async () => (await sam.use("runs_get", { run })).run.state).toBe("succeeded");
  await page.getByRole("link", { name: "Closed", exact: true }).click();
  await expect(asked).toContainText("Decided: Ship");
  await say(page, "Sam answered, and the release went on at once. Who decided, and when, stays on record.");
});

test("a channel is shared with another organization, which decides who joins", async ({ browser, page, request }) => {
  const sam = await core(request);
  const { id: channel } = await sam.use("chat_create_channel", { name: "joint-launch", purpose: "What both companies launch together" });
  await signIn(page);
  await open(page, `chat/c/${channel}?show=details`);
  await page.getByRole("button", { name: "Share with another organization" }).click();
  await page.getByRole("button", { name: "Make a code" }).click();
  const code = (await page.getByLabel("Code", { exact: true }).textContent()) ?? "";
  await page.getByRole("dialog").getByRole("button", { name: "Close" }).last().click();
  await expect(page.getByText("not taken up yet")).toBeVisible();

  // Someone who administers the other organization enters it there.
  const theirs = await browser.newContext();
  const there = await theirs.newPage();
  await signInToEmpty(there);
  await there.goto(`/${EMPTY}/chat/settings`);
  await there.getByRole("button", { name: "Enter a code" }).click();
  const field = there.getByRole("textbox", { name: "Code from the other organization" });
  await field.fill(code.slice(0, -1));
  await there.getByRole("button", { name: "Connect", exact: true }).click();
  await expect(there.getByRole("alert")).toContainText("not a whole code");
  await field.fill(code);
  await there.getByRole("button", { name: "Connect", exact: true }).click();
  await expect(there.getByText("joint-launch")).toBeVisible();
  await expect(there.getByText("0 of you are in it.")).toBeVisible();

  // Both see it without reloading, and either can end it.
  await expect(page.locator(".shared-mark")).toContainText("Shared with");
  await there.getByRole("button", { name: "Leave channel" }).click();
  await there.getByRole("alertdialog").getByRole("button", { name: "Leave channel" }).click();
  await expect(there.getByText("Not shared any more")).toBeVisible();
  await expect(page.locator(".shared-mark")).toHaveCount(0);
  await theirs.close();
});

test.describe("a channel of two companies", () => {
  let cookies: Cookie[] = [];
  /** What Sam does in the other organization, with a browser of their own. */
  const there = async (browser: Browser, work: (use: (op: string, input: object) => Promise<any>) => Promise<void>) => {
    const context = await browser.newContext();
    const page = await context.newPage();
    await signInToEmpty(page);
    await work(async (op, input) => {
      const answer = await page.request.post(`/api/v1/${EMPTY}/${op}`, { data: input });
      expect(answer.ok(), await answer.text()).toBe(true);
      return (await answer.json()).output;
    });
    await context.close();
  };
  let before = "";
  // Before the film begins: Rhea has an account, and administers the other organization.
  test.beforeAll(async ({ browser }) => {
    await there(browser, async (use) => {
      before = (await use("access.organization", {})).name;
      await use("access.change_organization", { name: "Harbor" });
      await use("access.invite", { email: "rhea@example.com" });
      const link = /http\S+\/join\/\S+/.exec((await mail("rhea@example.com", /invited you/)).body)?.[0] ?? "";
      const context = await browser.newContext();
      const page = await context.newPage();
      await Keys.on(page);
      await page.goto(link);
      await signUp(page, "Rhea", "rhea@example.com");
      await page.getByRole("button", { name: /^Join/ }).click();
      await expect(page.getByRole("navigation", { name: "Main screens" }).filter({ visible: true })).toBeVisible();
      const { items } = await use("access.members", {});
      await use("access.set_role", { member: items.find((m: { name: string }) => m.name === "Rhea").id, role: "admin" });
      cookies = await context.cookies();
      await context.close();
    });
  });
  test.afterAll(async ({ browser }) => {
    await there(browser, async (use) => {
      await use("access.change_organization", { name: before });
    });
  });

  test("two companies talk in one channel, and each decides who of its own is there", { tag: "@film" }, async ({ page, request }) => {
    const sam = await core(request);
    const { id: channel } = await sam.use("chat_create_channel", { name: "partner-launch", purpose: "What both companies launch together" });
    await sam.use("chat_post", { conversation: `channel:${channel}`, text: "We launch on **Thursday**. The page is ready to read." });
    const secret = randomBytes(32).toString("hex");
    const share = await sam.use("chat_share_channel", { channel, hash: createHash("sha256").update(secret).digest("hex") });

    await page.context().addCookies(cookies);
    await page.goto(`/${EMPTY}/chat/settings`);
    await say(page, "Rhea runs Harbor. Sam's company has shared a channel, and sent her a code.");
    await page.getByRole("button", { name: "Enter a code" }).click();
    await page.getByRole("textbox", { name: "Code from the other organization" }).evaluate((e, code) => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(e, code);
      e.dispatchEvent(new Event("input", { bubbles: true }));
    }, `${org}/${share.id}/${secret}`);
    await say(page, "She decides who of her own people joins. Sam's company cannot.");
    await page.getByRole("combobox", { name: "Add a member" }).fill("Rhea");
    await page.getByRole("option", { name: "Rhea" }).click();
    await page.getByRole("button", { name: "Connect", exact: true }).click();
    await expect(page.getByText("1 of you is in it.")).toBeVisible();
    await say(page, "It is connected. Both see how long messages are kept: the shorter time of the two.");

    await page.getByRole("link", { name: "partner-launch" }).first().click();
    await expect(says(page, "We launch on")).toBeVisible();
    await expect(page.locator(".shared-mark")).toContainText("Shared with Harbor");
    await say(page, "She reads what was said before, and everyone sees that the channel is shared.");
    await write(page, "Write to partner-launch", "We can have the shop ready by Wednesday.");
    await expect(says(page, "ready by Wednesday")).toBeVisible();
    await sam.use("chat_post", { conversation: `channel:${channel}`, text: "Then we test together on Wednesday evening." });
    await expect(says(page, "test together")).toBeVisible();
    await say(page, "Sam answers from the other company, in the same channel.");

    // She is a guest there: this channel and nothing else.
    await sam.use("chat_stop_sharing", { share: share.id });
    await expect(says(page, "test together")).toHaveCount(0);
    await say(page, "Either side can end it. Sam's company does, and Rhea cannot read it any more.");
  });
});

/** What the stand-in model says to someone who asks it to look into slow exports. */
const scouting: Line[] = [
  { uses: [["plan", { milestones: [{ text: "Look for work about exports", done: false }, { text: "Open what is missing", done: false }] }]] },
  { uses: [["use", { operation: "tickets.list", input: { team: "core", text: "export" } }]] },
  { uses: [["plan", { milestones: [{ text: "Look for work about exports", done: true }, { text: "Open what is missing", done: false }] }]] },
  { uses: [["use", { operation: "tickets.create", input: { team: "core", title: "Exports of more than 10,000 rows time out" } }]] },
  { uses: [["finish", { outcome: "done", summary: "Nobody was working on this, so I opened a ticket with what you both found.", attention: ["Someone has to say how large an export may be."] }]] },
];

test("an agent that is mentioned does the work, and answers in the thread", { tag: "@film" }, async ({ page, request }) => {
  const sam = await core(request);
  const mind = new Mind((turn) => scouting[Math.min(turn, scouting.length - 1)] as Line, process.env.RECORD === "1" ? 4000 : 200);
  const provider = await sam.use("providers_connect", {
    kind: "compatible",
    name: "Models for chat",
    address: await mind.start(),
    models: [{ name: "helper-large", context: 100_000, output: 4000, costs: { input: 1, output: 5 } }],
  });
  try {
    const text = `name = "Finder"\nabout = "Looks into things"\nmodel = "helper-large"\ntools = ["tickets.*"]\nmay = { write = ["team:core"] }\ninstructions = "Look first, then open what is missing."\n`;
    await sam.use("agents_save", { text });
    const eve = await Agent.join(request, "Eve", "core");
    await signIn(page);
    await page.getByRole("navigation", { name: "Main screens" }).filter({ visible: true }).getByRole("link", { name: "Talk" }).click();
    const channel = await newChannel(page, "exports", "Everything about getting data out");
    await sam.use("chat_add_members", { channel, members: [eve.id] });
    await eve.use("chat_post", { conversation: `channel:${channel}`, text: "Large exports fail since last week. Small ones are fine." });
    await expect(says(page, "Large exports fail")).toBeVisible();
    await say(page, "Finder is an agent. Sam mentions it, just like a colleague.");
    await write(page, "Write to exports", "@finder is anyone on this? If not, open a ticket.");
    await page.getByRole("link", { name: "1 reply" }).click();
    const thread = page.getByLabel("Thread", { exact: true });
    const answer = thread.getByRole("article", { name: /^Finder/ });
    await say(page, "It answers in the thread. While it works, this one message says how far it is.");
    await expect(answer).toContainText("Nobody was working on this", { timeout: 60_000 });
    await expect(answer).toContainText("Done");
    await expect(answer).toHaveCount(1);
    expect(mind.heard[0]?.messages.some((m) => m.content.includes("Large exports fail"))).toBe(true);
    await say(page, "Now the same message is the answer. Finder saw only what everyone in this channel may see.");
    const { items } = await sam.use("tickets_list", { team: "core" });
    expect(items.some((x: { title: string }) => x.title.startsWith("Exports of more than"))).toBe(true);
    await look(page);
    await page.screenshot({ path: "../evidence-out/mention.png" });
  } finally {
    await sam.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});

test("posts by a workflow are marked, grouped, and muted without muting people", { tag: "@film" }, async ({ page, request, browser }) => {
  const sam = await core(request);
  // Lin is a person, so what Lin writes is not muted with the automation.
  const { id, cookies } = await member(browser, "Lin Park");
  const signedIn = await browser.newContext();
  await signedIn.addCookies(cookies);
  const lin = {
    id,
    use: async (tool: string, input: object) => {
      const answer = await signedIn.request.post(`/api/v1/${org}/${tool.replace("_", ".")}`, { data: input });
      expect(answer.ok(), await answer.text()).toBe(true);
      return (await answer.json()).output;
    },
  };
  await sam.use("access_give", { place: "team:core", to: { member: lin.id }, level: "manage" });
  const { id: channel } = await sam.use("chat_create_channel", { name: "builds", purpose: "What gets built", members: [lin.id] });
  const at = `channel:${channel}`;
  const text = `name = "Nightly build"

[[on]]
by_hand = true

[may]
write = ["${at}"]

[[steps]]
id = "tell"
each = ["Linux", "macOS", "Windows", "Android", "iOS"]
act = { op = "chat.post", input = { conversation = "${at}", text = "{{ each }} is built." } }
`;
  const { id: workflow } = await lin.use("workflows_save", { place: "team:core", text });
  await lin.use("workflows_turn_on", { workflow });
  const build = async () => {
    const { id: run } = await lin.use("workflows_start", { workflow });
    await expect.poll(async () => (await lin.use("runs_get", { run })).run.state).toBe("succeeded");
  };
  await build();
  await lin.use("chat_post", { conversation: at, text: "All of them are through. Good night." });

  await signIn(page);
  await page.getByRole("navigation", { name: "Main screens" }).filter({ visible: true }).getByRole("link", { name: "Talk" }).click();
  const line = page.locator(".chat-side").getByRole("link", { name: /^builds/ });
  await expect(line).toContainText("6 new messages");
  await line.click();
  await expect(says(page, "All of them are through.")).toBeVisible();
  const posts = page.locator(".message[data-auto=true]");
  await expect(posts).toHaveCount(5);
  await expect(posts.first()).toContainText("Workflow");
  await expect(says(page, "All of them are through.")).not.toContainText("Workflow");
  await say(page, "A workflow posted five results, and then Lin wrote. Posts by a workflow say so and look different.");
  // Once they were read, the earlier ones no longer take up the screen.
  await expect(line).not.toContainText("new message");
  await page.reload();
  await expect(posts).toHaveCount(2);
  await say(page, "Once Sam has read them, the earlier ones fold into one line.");
  await page.getByRole("button", { name: /^Show 3 earlier posts by/ }).click();
  await expect(posts).toHaveCount(5);
  await say(page, "They are still there for whoever wants them.");

  await page.getByRole("link", { name: "2 members" }).click();
  await page.getByLabel("Mute only automation").click();
  await expect(page.getByLabel("Mute only automation")).toBeChecked();
  await say(page, "Sam no longer wants to be told what workflows post here, and still wants to hear from people.");
  await page.getByRole("link", { name: "Decisions" }).click();
  await build();
  await lin.use("chat_post", { conversation: at, text: "Can someone look at the Windows one?" });
  await expect(line).toContainText("1 new message");
  await say(page, "The workflow posted five more, and Lin asked something. Only what Lin wrote counts as new.");
});
