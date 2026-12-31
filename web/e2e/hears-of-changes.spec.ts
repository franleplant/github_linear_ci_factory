import { expect, test } from "./film";
import { member } from "./person";
import { Agent, open } from "./product";

// The page tells the server what it shows each time it asks. While one part takes the place of another, an answer
// that is still on its way belongs to neither, and the server no longer watches it.
test("what is settled goes away, also if the page went on before its list was there", async ({ page, request, browser }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Thatch loft", handle: "thatch-loft", visibility: "organization" });
  const ines = await member(browser, "Ines Reedcutter");
  await boss.use("access_give", { place: "team:thatch-loft", to: { member: ines.id }, level: "manage" });
  for (const [name, title] of [["Reed bundler", "Tie the reeds with a tarred rope"], ["Reed binder", "Tie the reeds with the tarred rope"]] as const) {
    const agent = await Agent.join(request, name, "thatch-loft");
    await boss.use("access_set_sponsor", { agent: agent.id, sponsor: { member: ines.id } });
    const { id } = await boss.use("tickets_create", { team: "thatch-loft", title, unrelated: true });
    await agent.use("tickets_claim", { ticket: id });
  }

  await page.context().addCookies(ines.cookies);
  await open(page, "home");
  const pair = page.getByRole("link", { name: /Two tickets that are worked on seem to ask for the same/ });
  await expect(pair).toBeVisible();
  const go = (name: string) => page.getByRole("navigation", { name: "Main screens" }).getByRole("link", { name }).click();
  await go("Tickets");
  await expect(page.getByRole("heading", { name: "Tickets", level: 1 })).toBeVisible();

  // Whoever comes back sees the list as it was, and the new answer comes late.
  let asked = () => {};
  let arrive = () => {};
  const again = new Promise<void>((r) => (asked = r));
  const late = new Promise<void>((r) => (arrive = r));
  let held = false;
  await page.route("**/home.show", async (route) => {
    if (held) return route.continue();
    held = true;
    const answer = await route.fetch();
    asked();
    await late;
    await route.fulfill({ response: answer });
  });
  // What is said about looking at it makes the page ask once more, so that comes after the late answer.
  let look = () => {};
  const looked = new Promise<void>((r) => (look = r));
  await page.route("**/home.look", async (route) => {
    if (held) await looked;
    await route.continue();
  });
  await go("Inbox");
  await again;
  await pair.click();
  const only = page.getByRole("button", { name: "Only: Tie the reeds with a tarred rope" });
  await expect(page.getByRole("article").getByRole("link", { name: /Tie the reeds with the tarred rope/ })).toContainText("In progress");
  const came = page.waitForResponse("**/home.show");
  arrive();
  await (await came).finished();
  look();
  await only.click();
  const sure = page.getByRole("alertdialog");
  if (await sure.isVisible()) await sure.getByRole("button").last().click();
  await expect(only).toHaveCount(0);
  await page.unrouteAll({ behavior: "ignoreErrors" });
});
