import { expect, look, say, test } from "./film";
import { Code } from "./machine";
import { member } from "./person";
import { Agent, open } from "./product";

test("someone sees whose wish work serves, and settles what nobody asked for", { tag: "@film" }, async ({ page, request, browser }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Windmill", handle: "mill", visibility: "organization" }).catch(() => undefined);
  const agent = await Agent.join(request, "Miller", "mill");
  // Someone else answers for it, because the first screen of the owner is full of what other scripts left.
  const wynn = await member(browser, "Wynn Aldous");
  await boss.use("access_give", { place: "team:mill", to: { member: wynn.id }, level: "manage" });
  await boss.use("access_set_sponsor", { agent: agent.id, sponsor: { member: wynn.id } });
  const code = await Code.create(boss, "sails", { "sails.sh": "echo still\n" });
  await boss.use("access_give", { place: `repo:${code.id}`, to: { member: (await agent.use("access_me", {})).id }, level: "write" });
  await boss.use("access_give", { place: `repo:${code.id}`, to: { member: wynn.id }, level: "write" });
  const goal = (await boss.use("projects_create", { name: "Flour by spring", goal: "The mill grinds again.", teams: ["mill"] })).id;
  const asked = (await boss.use("tickets_create", { team: "mill", title: "Make the sails turn", description: "They have to turn in a light wind too.", project: goal })).id;
  code.push("turn", { "sails.sh": "echo turning\n" }, "Turn the sails");
  const { pull } = await agent.use("pulls_create", { repo: code.id, branch: "turn", title: "Let the sails turn", description: "They now turn from two knots.", unsure: {}, closes: [asked] });

  await page.context().addCookies(wynn.cookies);
  await open(page, `pulls/${pull.id}`);
  const way = page.getByRole("list", { name: "From who wanted it to this" });
  await expect(way).toContainText("They have to turn in a light wind too.");
  await expect(page.getByRole("list", { name: "What it is for" })).toContainText("Flour by spring");
  await way.scrollIntoViewIfNeeded();
  await say(page, "An agent made this change. Beside it is whose wish it serves: the person's own words, and the goal behind them.");

  const own = (await agent.use("tickets_create", { team: "mill", title: "Paint the mill purple" })).id;
  await agent.use("tickets_claim", { ticket: own });
  await open(page, "tickets/mill/open");
  const row = page.getByRole("listitem").filter({ hasText: "Paint the mill purple" });
  await expect(row).toContainText("Nobody asked for this");
  await say(page, "The agent also began something that nobody asked for. That is marked in every list.");

  await open(page, "agents/flags");
  const astray = page.getByRole("list", { name: "Nobody asked for this" }).getByRole("listitem").filter({ hasText: "Paint the mill purple" });
  await expect(astray).toContainText("Miller");
  await astray.scrollIntoViewIfNeeded();
  await say(page, "Whoever looks for odd behavior finds all such work in one place, also when it is over and merged.");

  await open(page, "home");
  await page.getByRole("link", { name: "Paint the mill purple" }).first().click();
  await expect(page.getByRole("article")).toContainText("Nobody asked for this work.");
  await say(page, "It is on Now for whoever answers for the agent. They can stop it, or say that they want it.");
  await page.getByRole("button", { name: "I want this" }).click();
  // Other scripts leave work behind that nobody asked for either.
  const unasked = page.getByRole("listitem").filter({ hasText: "Paint the mill purple" }).filter({ hasText: "Nobody asked for this work." });
  await expect(unasked).toHaveCount(0);

  await open(page, `tickets/t/${own}`);
  await expect(way).toContainText("Said that they want this.");
  await expect(page.getByText("Nobody asked for this")).toHaveCount(0);
  await way.scrollIntoViewIfNeeded();
  await say(page, "Now it is Wynn's wish, and the ticket says so.");
  await look(page);
  await open(page, "agents/flags");
  await expect(page.getByRole("heading", { name: "What is watched for" })).toBeVisible();
  await expect(astray).toHaveCount(0);
});
