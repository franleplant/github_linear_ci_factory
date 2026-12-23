import { expect, look, say, test } from "./film";
import { Code } from "./machine";
import { Agent, signIn, signInToEmpty } from "./product";

test.beforeAll(async ({ request }) => {
  // After a failure this starts again, and the team is there already.
  await Agent.owner(request).use("access_create_team", { name: "Harbour", handle: "quay", visibility: "organization" }).catch(() => undefined);
});

test("home shows what needs someone, whoever is held up first", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  const me = (await boss.use("access_me", {})).id;
  const agent = await Agent.join(request, "Porter", "quay");
  const its = (await agent.use("access_me", {})).id;
  const add = async (title: string, more: object = {}) => (await boss.use("tickets_create", { team: "quay", title, ...more })).id as string;
  const flag = await add("Hoist the storm flag", { assignee: me, priority: 0 });
  const winch = await add("Choose a winch for the jetty", { assignee: me });
  const fit = await add("Fit the winch", { assignee: its });
  await boss.use("tickets_link", { ticket: fit, kind: "blocked_by", other: winch });
  await add("Paint the bollards", { assignee: me });

  await signIn(page);
  await expect(page.getByRole("heading", { name: "Now", exact: true })).toBeVisible();
  const waiting = page.getByRole("list", { name: "Agents wait for you" }).getByRole("listitem").filter({ hasText: "Choose a winch" });
  await expect(waiting).toContainText("Porter");
  await expect(waiting).toContainText("1 ticket waits for it");
  await expect(page.getByRole("list", { name: "holding nobody up" }).getByRole("listitem").filter({ hasText: "storm flag" })).toContainText("Urgent");
  await say(page, "This is what needs Sam now. An agent, Porter, cannot go on without a decision about the winch, so that comes first.");
  await say(page, "The storm flag is urgent, but it holds nobody up, so it comes after.");
  await page.screenshot({ path: "../evidence-out/home.png" });
  // J goes through all of the lists as one.
  await page.keyboard.press("j");
  await expect(page.locator("main ul.rows > li").first().locator("a.row-main")).toBeFocused();
  await page.keyboard.press("j");
  await expect(page.locator("main ul.rows > li").nth(1).locator("a.row-main")).toBeFocused();

  await say(page, "Sam chooses a winch, takes the ticket and finishes it, all from here.");
  await waiting.getByRole("button", { name: "Claim Choose a winch for the jetty" }).click();
  await expect(waiting).toContainText("You are working on this ticket.");
  await waiting.getByRole("button", { name: "Finish Choose a winch for the jetty" }).click();
  await expect(waiting).toHaveCount(0);
  await say(page, "It left the list by itself. Nothing has to be ticked off.");

  const { id: channel } = await boss.use("chat_create_channel", { name: "jetty", purpose: "Work on the jetty" });
  await boss.use("chat_add_members", { channel, members: [its] });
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
  await expect(asked).toContainText("Only you were asked to decide this.");
  await expect(asked.getByRole("button").first()).toHaveAccessibleName(/^Grease it/);
  await expect(asked).toContainText("Recommended. Done today, and again in spring");
  await asked.scrollIntoViewIfNeeded();
  await say(page, "Porter asks a question that only Sam can answer. The options are right here, with what happens for each.");
  await page.screenshot({ path: "../evidence-out/home-decision.png" });
  await asked.getByRole("button", { name: /^Grease it/ }).click();
  await expect(asked).toHaveCount(0);
  await agent.use("chat_post", { conversation: `channel:${channel}`, text: `@member:${me} thank you, I am on it.` });
  const wrote = page.getByRole("list", { name: "holding nobody up" }).getByRole("listitem").filter({ hasText: "thank you, I am on it." });
  await expect(wrote).toContainText("You were mentioned here.");
  await say(page, "Porter answers. What is said to Sam is here too, until it is read.");
  await wrote.getByRole("button", { name: /^Mark as read/ }).click();
  await expect(wrote).toHaveCount(0);

  const porter = page.locator(".home-agent").filter({ hasText: "Porter" });
  await expect(porter).toContainText("Doing nothing right now");
  await agent.use("tickets_claim", { ticket: fit });
  await expect(porter).toContainText("Fit the winch");
  await expect(porter).toContainText("It is working on this ticket.");
  await porter.scrollIntoViewIfNeeded();
  await say(page, "Below are the agents Sam answers for. Porter has already begun on what was held up.");
  await look(page);

  const code = await Code.create(boss, "jetty", { "winch.txt": "none\n" });
  await boss.use("access_give", { place: `repo:${code.id}`, to: { member: its }, level: "write" });
  const head = code.push("winch", { "winch.txt": "fitted\n" }, "Fit the winch");
  const { pull } = await agent.use("pulls_create", { repo: code.id, branch: "winch", title: "Fit the winch to the jetty", description: "It lifts.", closes: [fit] });
  await agent.use("pulls_ask_review", { pull: pull.id, who: [{ member: me }] });
  const review = page.getByRole("list", { name: "Agents wait for you" }).getByRole("listitem").filter({ hasText: "Fit the winch to the jetty" });
  await expect(review).toContainText("You were asked to review this pull request.");
  // It is looked at first, so nothing here approves it.
  await expect(review.getByRole("button")).toHaveCount(0);
  await review.scrollIntoViewIfNeeded();
  await say(page, "Porter asks Sam for a review. A change is not approved from here, because Sam should look at it first.");
  await boss.use("pulls_merge", { pull: pull.id, head });
  const landed = page.getByRole("list", { name: "Landed since your last visit" }).getByRole("listitem").filter({ hasText: "Fit the winch to the jetty" });
  await expect(landed).toContainText("Your agent's work");
  await landed.scrollIntoViewIfNeeded();
  await say(page, "Once it merged, it is among what landed since Sam last looked.");
  await page.screenshot({ path: "../evidence-out/home-landed.png", fullPage: true });
  // The number in the menu counts what needs Sam. On Now it is beside the page, and elsewhere beside Now.
  const { needs } = await boss.use("home_count", {});
  const side = page.locator(".side");
  await expect(side.getByRole("link", { name: /^What needs you/ }).locator(".badge")).toHaveText(String(needs));
  await boss.use("tickets_cancel", { ticket: flag, reason: "The storm is over." });
  await expect(page.getByText("Hoist the storm flag")).toHaveCount(0);
  await expect(side.getByRole("link", { name: /^What needs you/ }).locator(".badge")).toHaveText(String(needs - 1));
  await side.getByRole("link", { name: "Work" }).click();
  await expect(side.getByRole("link", { name: /^Now/ }).locator(".badge")).toHaveText(String(needs - 1));
});

test("a new organization starts with its first team", async ({ page }) => {
  await signInToEmpty(page);
  await expect(page.getByRole("button", { name: "Create the Core team" })).toBeVisible();
});
