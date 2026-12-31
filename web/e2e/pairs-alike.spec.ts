import { expect, test } from "./film";
import { member } from "./person";
import { Agent, open } from "./product";

test("a ticket that is like two others is looked at with each of them", async ({ page, request, browser }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Sundial court", handle: "sundial-court", visibility: "organization" });
  const petra = await member(browser, "Petra Gnomon");
  await boss.use("access_give", { place: "team:sundial-court", to: { member: petra.id }, level: "manage" });
  const made: string[] = [];
  for (const [name, title] of [["Dial graver", "Engrave the hours on a marble dial"], ["Dial setter", "Engrave the hours on the marble dial"], ["Dial washer", "Engrave the hours on this marble dial"]] as const) {
    const agent = await Agent.join(request, name, "sundial-court");
    await boss.use("access_set_sponsor", { agent: agent.id, sponsor: { member: petra.id } });
    const { id } = await boss.use("tickets_create", { team: "sundial-court", title, unrelated: true });
    await agent.use("tickets_claim", { ticket: id });
    made.push(id);
  }
  await page.context().addCookies(petra.cookies);
  await open(page, "home");
  const pairs = page.getByRole("link", { name: /Two tickets that are worked on seem to ask for the same/ });
  await expect(pairs).toHaveCount(3);
  const seen = new Set<string>();
  for (const i of [0, 1, 2]) {
    await pairs.nth(i).click();
    const both = page.getByRole("article").getByRole("link", { name: /Engrave the hours/ });
    await expect(both).toHaveCount(2);
    seen.add((await both.evaluateAll((all) => all.map((a) => a.getAttribute("href")))).sort().join());
    await page.goBack();
    await expect(pairs).toHaveCount(3);
  }
  // The owner sees them too, and other scripts look for a pair of their own.
  for (const ticket of made) await boss.use("tickets_cancel", { ticket, reason: "The dial is engraved." });
  expect(seen.size).toBe(3);
});
