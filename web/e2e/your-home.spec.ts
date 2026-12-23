import { expect, look, say, test } from "./film";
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
  await expect(page.getByRole("heading", { name: "Home", exact: true })).toBeVisible();
  const waiting = page.getByRole("list", { name: "Agents wait for you" }).getByRole("listitem").filter({ hasText: "Choose a winch" });
  await expect(waiting).toContainText("Porter");
  await expect(waiting).toContainText("1 ticket waits for it");
  await expect(page.getByRole("list", { name: "holding nobody up" }).getByRole("listitem").filter({ hasText: "storm flag" })).toContainText("Urgent");
  await say(page, "Home shows what needs Sam now. An agent, Porter, cannot go on without a decision about the winch, so that comes first.");
  await say(page, "The storm flag is urgent, but it holds nobody up, so it comes after.");
  await page.screenshot({ path: "../evidence-out/home.png" });
  // J goes through all of the lists as one.
  await page.keyboard.press("j");
  await expect(page.locator("main ul.rows > li").first().locator("a.row-main")).toBeFocused();
  await page.keyboard.press("j");
  await expect(page.locator("main ul.rows > li").nth(1).locator("a.row-main")).toBeFocused();

  await say(page, "Sam chooses a winch, and the ticket is done.");
  const { hold } = await boss.use("tickets_claim", { ticket: winch });
  await boss.use("tickets_finish", { ticket: winch, epoch: hold.epoch });
  await expect(waiting).toHaveCount(0);
  await say(page, "It left Home by itself. Nothing has to be ticked off.");

  const porter = page.locator(".home-agent").filter({ hasText: "Porter" });
  await expect(porter).toContainText("Doing nothing right now");
  await agent.use("tickets_claim", { ticket: fit });
  await expect(porter).toContainText("Fit the winch");
  await expect(porter).toContainText("It is working on this ticket.");
  await porter.scrollIntoViewIfNeeded();
  await say(page, "Below are the agents Sam answers for. Porter has already begun on what was held up.");
  await look(page);
  await boss.use("tickets_cancel", { ticket: flag, reason: "The storm is over." });
  await expect(page.getByText("Hoist the storm flag")).toHaveCount(0);
});

test("a new organization starts with its first team", async ({ page }) => {
  await signInToEmpty(page);
  await expect(page.getByRole("button", { name: "Create the Core team" })).toBeVisible();
});
