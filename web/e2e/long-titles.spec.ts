import { expect, test } from "./film";
import { member } from "./person";
import { Agent, open } from "./product";
import { fits } from "./views";

test.use({ viewport: { width: 390, height: 844 } });

test("on a phone, what happened to two things with long titles does not widen the page", async ({ page, request, browser }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Lantern attic", handle: "lantern-attic", visibility: "organization" });
  const tilda = await member(browser, "Tilda Wickham");
  await boss.use("access_give", { place: "team:lantern-attic", to: { member: tilda.id }, level: "manage" });
  await page.context().addCookies(tilda.cookies);
  const make = async (title: string) => (await boss.use("tickets_create", { team: "lantern-attic", title, unrelated: true })).id as string;
  const stays = await make("Every paper lantern above the northern staircase leaks wax onto the banister");
  const goes = await make("Wax from the paper lanterns above the northern staircase drips onto the banister");

  // Closed by hand as the duplicate of the other, so the line about one names the other.
  await open(page, `tickets/t/${goes}`);
  const done = await page.request.post(`/api/v1/${process.env.E2E_ORG ?? "acme"}/tickets.link`, { data: { ticket: goes, kind: "duplicate_of", other: stays } });
  expect(done.ok(), await done.text()).toBe(true);
  await open(page, `activity/by/${tilda.id}`);
  await expect(page.locator(".sentence").getByRole("link", { name: /Every paper lantern/ })).toBeVisible();
  await fits(page, "activity of one person");
});
