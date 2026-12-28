import { expect, say, test } from "./film";
import { Code } from "./machine";
import { member } from "./person";
import { Agent, asSam, open } from "./product";

test.use({ video: "off", full: false });

test("whoever answers for many agents sees who publishes alone, and has all of them ask first with one form", async ({ browser, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { handle: "greenhouse", name: "Greenhouse" });
  const code = await Code.create(boss, "greenhouse-app", { "README.md": "# Greenhouse\n" });
  const place = `repo:${code.id}`;
  const iris = await member(browser, "Iris Fernside");
  for (const to of [{ place, level: "write" }, { place: "team:greenhouse", level: "write" }]) await asSam(request, "access_give", { ...to, to: { member: iris.id } });
  const names = ["Fern waterer", "Fern pruner", "Fern seller", "Fern counter"];
  const agents: Agent[] = [];
  for (const name of names) {
    const a = await Agent.at(request, name, place);
    await asSam(request, "access_set_sponsor", { agent: a.id, sponsor: { member: iris.id } });
    agents.push(a);
  }
  const [waterer, pruner] = agents as [Agent, Agent];
  const version = (tag: string) => ({ repo: code.id, tag, at: "main", title: `Greenhouse ${tag}`, notes: "Grows evenly." });
  await waterer.use("code_create_release", version("v1.0.0"));

  const context = await browser.newContext();
  await context.addCookies(iris.cookies);
  const page = await context.newPage();
  await open(page, "agents/alone");
  const step = page.locator(".alone-steps > details").filter({ hasText: "Publish versions" });
  const line = step.locator("summary");
  // Only hers are counted, among all that are there.
  await expect(line).toContainText("4 alone");
  await say(page, "Iris answers for four agents. All of them publish alone.");
  await line.click();
  const row = (name: string) => step.getByRole("listitem").filter({ hasText: name });
  await expect(step.getByRole("listitem")).toHaveCount(4);
  await expect(row("Fern waterer").getByRole("link", { name: /Greenhouse v1.0.0/ })).toBeVisible();

  // One change for all of them, and one is left out again.
  await step.getByRole("checkbox", { name: "All 4" }).check();
  await row("Fern seller").getByRole("checkbox").uncheck();
  await expect(step.getByRole("region", { name: "Save" })).toContainText("3 more ask first");
  await step.getByRole("button", { name: "Save" }).click();
  await expect(line).toContainText("1 alone");
  await expect(line).toContainText("3 ask first");
  await expect(step.getByRole("region", { name: "Save" })).toHaveCount(0);
  await expect(pruner.use("code_create_release", version("v1.1.0"))).rejects.toThrow(/needs a person's approval.*I want to look at each/s);

  // On the narrowest screen, too, with the keyboard, and back again.
  await page.setViewportSize({ width: 320, height: 700 });
  await row("Fern pruner").getByRole("checkbox").focus();
  await page.keyboard.press("Space");
  await expect(step.getByRole("region", { name: "Save" })).toContainText("1 decides alone from now on");
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  await step.getByRole("button", { name: "Save" }).click();
  await expect(line).toContainText("2 alone");
  await pruner.use("code_create_release", version("v1.1.0"));
  // What new ones ask is not hers to set.
  await expect(page.getByRole("button", { name: "Have new ones ask first" })).toHaveCount(0);
  await context.close();
});

test("a new agent begins with what whoever manages the organization set, and its page says why", async ({ browser, request }) => {
  await Agent.owner(request).use("access_create_team", { handle: "fern-nursery", name: "Fern nursery" });
  const wes = await member(browser, "Wes Orchard");
  await asSam(request, "access_set_role", { member: wes.id, role: "admin" });
  const context = await browser.newContext();
  await context.addCookies(wes.cookies);
  const page = await context.newPage();
  await open(page, "agents/alone");
  const fresh = page.locator("section").filter({ has: page.getByRole("heading", { name: "New agents" }) });
  await expect(fresh).toContainText("They ask nobody first.");
  await fresh.getByRole("button", { name: "Have new ones ask first" }).click();
  const form = page.getByRole("dialog");
  // What others see at once or cannot get back is ticked already. Others may add agents meanwhile, so only one stays.
  await expect(form.getByRole("checkbox", { name: "Publish versions" })).toBeChecked();
  await expect(form.getByRole("checkbox", { name: "Merge changes" })).not.toBeChecked();
  await form.getByRole("checkbox", { name: "Change who has access" }).uncheck();
  await form.getByRole("checkbox", { name: "Publish versions" }).uncheck();
  await form.getByRole("button", { name: "Save" }).click();
  await expect(fresh).toContainText("They ask a person first: Delete things.");
  await expect(fresh).toContainText("Wes Orchard: We get to know an agent before it does this alone.");

  await open(page, "agents/new");
  await expect(page.getByText("It asks a person first: Delete things. You can change that on its page.")).toBeVisible();
  const late = await Agent.at(request, "Orchard latecomer", "team:fern-nursery");
  await open(page, `agents/a/${late.id}`);
  const may = page.locator("details.folded", { has: page.getByRole("heading", { name: "What it may do" }) });
  await may.getByRole("heading", { name: "What it may do" }).click();
  await expect(may.getByRole("listitem").filter({ hasText: "Delete things" })).toContainText("Wes Orchard: We get to know an agent");

  // Put back, for whoever comes after.
  await open(page, "agents/alone");
  await fresh.getByRole("button", { name: "Change" }).click();
  await form.getByRole("checkbox", { name: "Delete things" }).uncheck();
  await form.getByRole("button", { name: "Save" }).click();
  await expect(fresh).toContainText("They ask nobody first.");
  await context.close();
});
