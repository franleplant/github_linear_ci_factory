import { expect, say, test } from "./film";
import { Code } from "./machine";
import { member } from "./person";
import { Agent, asSam, open } from "./product";

test.use({ video: "off", full: false });

test("whoever answers for an agent has it ask before it publishes, in two presses, and approves what it shows", async ({ browser, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { handle: "bakehouse", name: "Bakehouse" });
  const code = await Code.create(boss, "oven-app", { "README.md": "# Oven\n" });
  const place = `repo:${code.id}`;
  const [baker, other] = [await Agent.at(request, "Oven helper", place), await Agent.at(request, "Crumb helper", place)];
  // Ada answers for the agent. She writes in the repository and manages nothing.
  const ada = await member(browser, "Ada Ovens");
  for (const to of [{ place, level: "write" }, { place: "team:bakehouse", level: "write" }]) await asSam(request, "access_give", { ...to, to: { member: ada.id } });
  await asSam(request, "access_set_sponsor", { agent: baker.id, sponsor: { member: ada.id } });
  const version = (tag: string) => ({ repo: code.id, tag, at: "main", title: `Oven ${tag}`, notes: "Bakes evenly." });
  await baker.use("code_create_release", version("v1.0.0"));

  const context = await browser.newContext();
  await context.addCookies(ada.cookies);
  const page = await context.newPage();
  await open(page, `agents/a/${baker.id}`);
  const may = page.locator("details.folded", { has: page.getByRole("heading", { name: "What it may do" }) });
  await expect(may.locator("summary").first()).toContainText("Asks nobody first");
  await say(page, "Ada answers for an agent. Its page says that it asks nobody first.");
  await may.getByRole("heading", { name: "What it may do" }).click();
  const steps = may.getByRole("list", { name: "What it does alone, and what it asks first" });
  const publish = steps.getByRole("listitem").filter({ hasText: "Publish versions" });
  await expect(publish).toContainText("Alone");
  await expect(publish.getByRole("link", { name: /Oven v1.0.0/ })).toBeVisible();
  await expect(may.getByText(/It cannot do these.*Add tickets.*Delete things/)).toBeVisible();
  // Who gave it the access.
  await expect(may.locator(".given-by").first()).toBeVisible();

  await publish.getByRole("button", { name: "Have it ask first: Publish versions" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Have it ask" }).click();
  await expect(publish).toContainText("Asks first");
  await expect(publish).toContainText("Ada Ovens: I want to look at each of these first.");
  await expect(may.locator("summary").first()).toContainText("Asks first: Publish versions");

  // Only this agent waits.
  await other.use("code_create_release", version("v1.1.0"));
  await expect(baker.use("code_create_release", version("v1.2.0"))).rejects.toThrow(/needs a person's approval.*I want to look at each/s);
  await open(page, "");
  await page.getByRole("link", { name: /New release/ }).first().click();
  await expect(page.locator(".home-open")).toContainText("Oven v1.2.0");
  await page.locator(".home-open").getByRole("button", { name: "Answer" }).click();
  await expect(page.getByRole("link", { name: /New release/ })).toHaveCount(0);
  await baker.use("code_create_release", version("v1.2.0"));

  // On a phone, too, and back again.
  await page.setViewportSize({ width: 320, height: 700 });
  await open(page, `agents/a/${baker.id}`);
  await may.getByRole("heading", { name: "What it may do" }).click();
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  await publish.getByRole("button", { name: "Let it decide by itself: Publish versions" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Let it decide" }).click();
  await expect(publish).toContainText("Alone");
  await baker.use("code_create_release", version("v1.3.0"));
  await context.close();
});
