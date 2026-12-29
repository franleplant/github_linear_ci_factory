import { expect, look, say, test } from "./film";
import { Code } from "./machine";
import { member } from "./person";
import { Agent, open as go, org, signIn, signInToEmpty, toInbox } from "./product";

test.beforeAll(async ({ request }) => {
  // After a failure this starts again, and the team is there already.
  await Agent.owner(request).use("access_create_team", { name: "Harbour", handle: "quay", visibility: "organization" }).catch(() => undefined);
});

test("home shows what needs someone, whoever is held up first", { tag: "@film" }, async ({ page, request, browser }) => {
  const boss = Agent.owner(request);
  // Not the owner, for whom the other scripts leave more than one screen shows.
  const { id: me, cookies } = await member(browser, "Sam Quayle");
  await boss.use("access_give", { place: "team:quay", to: { member: me }, level: "manage" });
  const agent = await Agent.join(request, "Porter", "quay");
  const its = agent.id;
  const idle = await Agent.join(request, "Caulker", "quay");
  for (const x of [agent, idle]) await boss.use("access_set_sponsor", { agent: x.id, sponsor: { member: me } });
  const add = async (title: string, more: object = {}) => (await boss.use("tickets_create", { team: "quay", title, ...more })).id as string;
  const flag = await add("Hoist the storm flag", { assignee: me, priority: 0 });
  const winch = await add("Choose a winch for the jetty", { assignee: me, description: "The old one slips when it rains. It has to lift two tonnes.", criteria: ["It lifts two tonnes in the rain"] });
  const fit = await add("Fit the winch", { assignee: its });
  await boss.use("tickets_link", { ticket: fit, kind: "blocked_by", other: winch });
  await add("Paint the bollards", { assignee: me });

  await page.context().addCookies(cookies);
  await go(page, "home");
  await expect(page.getByRole("heading", { name: "Inbox", exact: true })).toBeVisible();
  const waiting = page.getByRole("list", { name: "Agents wait for you" }).getByRole("listitem").filter({ hasText: "Choose a winch" });
  const open = page.getByRole("article");
  const title = page.getByRole("heading", { level: 1 });
  await expect(page.getByRole("list", { name: "holding nobody up" }).getByRole("listitem").filter({ hasText: "storm flag" })).toContainText("Urgent");
  await say(page, "This is what needs Sam now. An agent, Porter, cannot go on without a decision about the winch, so that comes first.");
  await say(page, "The storm flag is urgent, but it holds nobody up, so it comes after.");
  await page.screenshot({ path: "../evidence-out/home.png" });
  // J goes through all of the lists as one.
  const at = page.locator("main ul.rows a.row-main:focus");
  await page.keyboard.press("j");
  await expect(at).toHaveText("Choose a winch for the jetty");
  await page.keyboard.press("j");
  await expect(at).not.toHaveText("Choose a winch for the jetty");
  await page.keyboard.press("k");
  await expect(at).toHaveText("Choose a winch for the jetty");
  await waiting.getByRole("link").click();
  await expect(title).toHaveText("Choose a winch for the jetty");
  await expect(open).toContainText("Porter");
  await expect(open).toContainText("1 ticket waits for it");
  // What the work is stands there too, so Sam need not open the ticket to know.
  await expect(open).toContainText("The old one slips when it rains.");
  await expect(open).toContainText("It lifts two tonnes in the rain");
  await expect(open.getByRole("link", { name: "Fit the winch" })).toBeVisible();
  // The one after it in the list is a key away, and so is the way back.
  await expect(page.getByRole("button", { name: "Next", exact: true })).toBeEnabled();
  await page.keyboard.press("]");
  await expect(title).not.toHaveText("Choose a winch for the jetty");
  // The name is there before the page is, and the key works once the page is.
  await expect(page.getByRole("button", { name: "Previous in the list" })).toBeEnabled();
  await page.keyboard.press("[");
  await expect(title).toHaveText("Choose a winch for the jetty");

  await say(page, "Sam chooses a winch, takes the ticket and finishes it, all from here.");
  await open.getByRole("button", { name: "Take ticket" }).click();
  await expect(open).toContainText("You are working on this ticket.");
  await open.getByRole("button", { name: "Finish" }).click();
  await expect(title).not.toHaveText("Choose a winch for the jetty");
  await toInbox(page);
  await expect(waiting).toHaveCount(0);
  await say(page, "It left the list by itself. Nothing has to be ticked off.");

  const { id: channel } = await boss.use("chat_create_channel", { name: "jetty", purpose: "Work on the jetty" });
  await boss.use("chat_add_members", { channel, members: [its, me] });
  await agent.use("decisions_ask", {
    conversation: `channel:${channel}`,
    question: "The winch squeaks. Do we grease it now or replace it?",
    options: [
      { label: "Replace it", consequence: "It takes three days" },
      { label: "Grease it", consequence: "Done today, and again in spring" },
    ],
    recommended: 1,
    ask: [me],
  });
  const asked = page.getByRole("list", { name: "Agents wait for you" }).locator(".home-row", { hasText: "The winch squeaks" });
  await asked.getByRole("link").click();
  await expect(open).toContainText("Only you were asked to decide this.");
  // What Porter would do is chosen already, but nothing is answered until Sam says so.
  const grease = open.getByRole("radio", { name: /^Grease it/ });
  await expect(grease).toBeChecked();
  await expect(open).toContainText("Recommended. Done today, and again in spring");
  await say(page, "Porter asks a question that only Sam can answer. The options are right here, with what happens for each.");
  await page.screenshot({ path: "../evidence-out/home-decision.png" });
  await say(page, "The keys 1 and 2 choose an option, and Enter gives the answer.");
  await page.keyboard.press("2");
  await expect(open.getByRole("radio", { name: /^Replace it/ })).toBeChecked();
  await page.keyboard.press("1");
  await expect(grease).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.getByText("Answered: Grease it")).toBeVisible();
  await toInbox(page);
  await expect(asked).toHaveCount(0);
  await agent.use("chat_post", { conversation: `channel:${channel}`, text: `@member:${me} thank you, I am on it.` });
  const wrote = page.getByRole("list", { name: "holding nobody up" }).getByRole("listitem").filter({ hasText: "thank you, I am on it." });
  await expect(wrote).toContainText("You were mentioned here.");
  await say(page, "Porter answers. What is said to Sam is here too, until it is read.");
  await wrote.getByRole("link").click();
  await open.getByRole("button", { name: /^Mark as read/ }).click();
  await expect(open.filter({ hasText: "thank you, I am on it." })).toHaveCount(0);
  await toInbox(page);
  await expect(wrote).toHaveCount(0);

  const porter = page.locator(".home-agent").filter({ hasText: "Porter" });
  // Those of whom nothing is recorded are only counted.
  await expect(page.getByText(/no open work on record/)).toBeVisible();
  await expect(porter).toHaveCount(0);
  await agent.use("tickets_claim", { ticket: fit });
  await expect(porter).toContainText("Fit the winch");
  await expect(porter).toContainText("It is working on this ticket.");
  await porter.scrollIntoViewIfNeeded();
  await say(page, "Below are the agents Sam answers for. Porter has already begun on what was held up.");
  await look(page);

  const code = await Code.create(boss, "winch-house", { "winch.txt": "none\n" });
  for (const who of [its, me]) await boss.use("access_give", { place: `repo:${code.id}`, to: { member: who }, level: "write" });
  const head = code.push("winch", { "winch.txt": "fitted\n" }, "Fit the winch");
  const { pull } = await agent.use("pulls_create", { unsure: {}, repo: code.id, branch: "winch", title: "Fit the winch to the jetty", description: "It lifts.", closes: [fit] });
  await agent.use("pulls_ask_review", { pull: pull.id, who: [{ member: me }] });
  const review = page.getByRole("list", { name: "Agents wait for you" }).getByRole("listitem").filter({ hasText: "Fit the winch to the jetty" });
  await expect(review).toContainText("You were asked to review this pull request.");
  // It is looked at first, so nothing here approves it.
  await review.getByRole("link").click();
  await expect(open.getByRole("link", { name: "Review" })).toBeVisible();
  await expect(open.getByRole("button")).toHaveCount(0);
  await say(page, "Porter asks Sam for a review. A change is not approved from here, because Sam should look at it first.");
  await toInbox(page);
  await boss.use("pulls_merge", { pull: pull.id, head });
  const landed = page.getByRole("list", { name: "Merged since your last visit" }).getByRole("listitem").filter({ hasText: "Fit the winch to the jetty" });
  await expect(landed).toContainText("Your agent's work");
  await landed.scrollIntoViewIfNeeded();
  await say(page, "Once it merged, it is among what landed since Sam last looked.");
  await page.screenshot({ path: "../evidence-out/home-landed.png", fullPage: true });
  // The number in the menu counts what needs Sam. On Now it is beside the page, and elsewhere beside Now.
  const side = page.locator(".side");
  let needs = 0;
  // Counted for Sam in person. Both are asked again until they agree, because a merge can still change something.
  await expect(async () => {
    needs = (await (await page.request.post(`/api/v1/${org}/home.count`, { data: {} })).json()).output.needs;
    await expect(side.getByRole("link", { name: /^Inbox/ }).locator(".badge")).toHaveText(String(needs), { timeout: 500 });
  }).toPass({ timeout: 10_000 });
  await boss.use("tickets_cancel", { ticket: flag, reason: "The storm is over." });
  await expect(page.getByText("Hoist the storm flag")).toHaveCount(0);
  await expect(side.getByRole("link", { name: /^Inbox/ }).locator(".badge")).toHaveText(String(needs - 1));
  await side.getByRole("link", { name: "Tickets" }).click();
  await expect(side.getByRole("link", { name: /^Inbox/ }).locator(".badge")).toHaveText(String(needs - 1));
});

test("on a phone what needs someone opens in place of the list, and answering leads on", async ({ page, request }) => {
  const boss = Agent.owner(request);
  const me = (await boss.use("access_me", {})).id;
  const agent = await Agent.join(request, "Stoker", "quay");
  const { id: channel } = await boss.use("chat_create_channel", { name: "boiler", purpose: "Keep it warm" });
  await boss.use("chat_add_members", { channel, members: [(await agent.use("access_me", {})).id] });
  await agent.use("decisions_ask", {
    conversation: `channel:${channel}`,
    question: "Do we burn oil or wood this winter?",
    options: [
      { label: "Oil", consequence: "Costs more, and nobody has to carry it" },
      { label: "Wood", consequence: "Someone fills the store every Monday" },
    ],
    recommended: 0,
    ask: [me],
  });
  await page.setViewportSize({ width: 390, height: 844 });
  await signIn(page);
  const row = page.locator(".home-row", { hasText: "Do we burn oil" });
  const open = page.getByRole("article");
  await expect(row).toBeVisible();
  await expect(open).toBeHidden();
  await row.getByRole("link").click();
  await expect(open).toContainText("Someone fills the store every Monday");
  await expect(row).toBeHidden();
  await look(page);
  await page.screenshot({ path: "../evidence-out/home-phone.png" });
  await toInbox(page);
  await expect(row).toBeVisible();
  await row.getByRole("link").click();
  await open.getByRole("radio", { name: "Wood" }).check();
  await open.getByRole("button", { name: "Answer Wood" }).click();
  // It says so, and what else needs someone is there in its place, or that nothing does.
  await expect(page.getByText("Answered: Wood")).toBeVisible();
  await expect(open.filter({ hasText: "Do we burn oil" })).toHaveCount(0);
  await toInbox(page);
  await expect(row).toHaveCount(0);
});

test("a new organization says how to begin, and leads to its first team", async ({ page }) => {
  await signInToEmpty(page);
  await expect(page.getByRole("heading", { name: "First steps" })).toBeVisible();
  await page.getByRole("link", { name: "Give it a ticket" }).click();
  await expect(page.getByRole("button", { name: "Create the Core team" })).toBeVisible();
});
