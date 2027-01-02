// An agent hands in work, and nothing shows that it does what was asked for. A person sends it back in one press.
import { expect, test } from "./film";
import { Code } from "./machine";
import { member } from "./person";
import { Agent, open } from "./product";

test.use({ video: "off", full: false });

test("what nothing shows goes back to its author in one press", async ({ browser, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { handle: "tansy-yard", name: "Tansy yard", visibility: "organization" });
  const tove = await member(browser, "Tove Tansy");
  await boss.use("access_give", { place: "team:tansy-yard", to: { member: tove.id }, level: "manage" });
  const code = await Code.create(boss, "tansy-till", { "price.ts": "2\n" });
  await boss.use("access_give", { place: `repo:${code.id}`, to: { member: tove.id }, level: "write" });
  const agent = await Agent.join(request, "Tansy one", "tansy-yard");
  await boss.use("access_give", { place: `repo:${code.id}`, to: { member: agent.id }, level: "write" });
  const criteria = ["Tansy cakes have a price", "Tansy cakes are cut", "Tansy cakes are fresh"];
  const ticket = (await boss.use("tickets_create", { team: "tansy-yard", title: "Sell tansy cakes", unrelated: true, criteria })).id as string;
  const push = (text: string) => {
    code.fetch();
    return code.push("tansy", { "cake.ts": text }, "Sell tansy cakes", "origin/main", { token: agent.token, email: "tansy@example.com" });
  };
  push("15\n");
  const { pull } = await agent.use("pulls_create", { repo: code.id, branch: "tansy", title: "Sell tansy cakes", description: "They cost 15.", closes: [ticket], unsure: {} });

  const context = await browser.newContext({ viewport: { width: 390, height: 844 } });
  await context.addCookies(tove.cookies);
  const page = await context.newPage();
  await open(page, `pulls/${pull.id}`);
  const claims = page.locator("#claims");
  const one = (text: string) => claims.locator(".claims > li").filter({ hasText: text });
  // What can be said about one of them is one press away.
  await expect(claims.getByRole("button", { name: "Ask its author to show these 3" })).toBeVisible();
  await expect(claims.getByRole("button", { name: "It may stay open" })).toHaveCount(0);
  await one("are fresh").locator("summary").first().click();
  await one("are fresh").getByRole("button", { name: "It may stay open" }).click();
  await claims.getByRole("button", { name: "Ask its author to show these 2" }).click();

  await expect(page.locator("#needed")).toContainText("Someone asks for evidence of 2 things");
  await expect(claims.getByRole("button", { name: /Ask its author/ })).toHaveCount(0);
  // Whoever sent it back has judged it, so the page does not offer to approve it.
  await expect(page.getByRole("button", { name: /^Approve/ })).toHaveCount(0);
  // Nobody assumed anything wrong, so the page does not say so.
  await expect(page.getByText("Assumed, because nobody had said")).toHaveCount(0);
  await one("are cut").locator("summary").first().click();
  await expect(one("are cut")).toContainText("Tove Tansy asked its author to show this");

  // They change their mind about one.
  await one("are cut").getByRole("button", { name: "It may stay open" }).click();
  await expect(page.locator("#needed")).toContainText("Someone asks for evidence of what its ticket asks for.");
  // Its agent pushes something that shows nothing, and the page says so and asks once more.
  push("16\n");
  await expect(page.locator("#needed")).toContainText("There are new commits, and nothing shows it yet.");
  await one("have a price").locator("summary").first().click();
  await expect(one("have a price").getByRole("button", { name: "It has to be shown" })).toBeVisible();
  await open(page, "home");
  await page.getByRole("link", { name: "Sell tansy cakes" }).click();
  await expect(page.getByText("still nothing shows what you asked evidence for")).toBeVisible();
  const after = await boss.use("tickets_get", { ticket });
  expect(after.ticket.criteria.map((c: { text: string }) => c.text)).toEqual(criteria);
  await context.close();
});
