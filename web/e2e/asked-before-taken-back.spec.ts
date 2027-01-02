// Whoever answers for an agent is asked when someone wants to take back what it merged (PR-7).
import { expect, test } from "./film";
import { Code } from "./machine";
import { member } from "./person";
import { Agent, open } from "./product";

test.use({ video: "off", full: false });

test("whoever answers for an agent is asked before its work is taken back", async ({ browser, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { handle: "jasper-yard", name: "Jasper yard", visibility: "organization" });
  const person = await member(browser, "Jona Jasper");
  await boss.use("access_give", { place: "team:jasper-yard", to: { member: person.id }, level: "manage" });
  const code = await Code.create(boss, "jasper-pages", { "a.md": "A\n" });
  await boss.use("access_give", { place: `repo:${code.id}`, to: { member: person.id }, level: "write" });
  const agent = await Agent.join(request, "Jasper one", "jasper-yard");
  await boss.use("access_give", { place: `repo:${code.id}`, to: { member: agent.id }, level: "write" });
  await boss.use("access_set_sponsor", { agent: agent.id, sponsor: { member: person.id } });
  const head = code.push("hours", { "hours.md": "Nine to five\n" }, "Print the hours", "origin/main", { token: agent.token, email: "jasper@example.com" });
  const title = "Print the jasper hours";
  const { pull } = await agent.use("pulls_create", { repo: code.id, branch: "hours", title, description: "As asked.", unsure: {} });
  await boss.use("pulls_merge", { pull: pull.id, head });
  const back = (await boss.use("pulls_revert", { pull: pull.id, reason: "These are the hours of the old shop." })).pull.id as number;

  const context = await browser.newContext({ baseURL: process.env.E2E_URL! });
  await context.addCookies(person.cookies);
  const page = await context.newPage();
  // Nor does the page of the agent count it as good any more.
  await open(page, `agents/a/${agent.id}`);
  const came = page.getByRole("list", { name: "What came of its work" }).getByRole("listitem").filter({ hasText: title });
  await expect(came).toContainText("To be taken back");
  await open(page, "home");
  await page.getByRole("link", { name: `Revert: ${title}` }).click();
  // Why it has to go stands beside the question.
  const need = page.getByRole("article", { name: `Revert: ${title}` });
  await expect(need).toContainText("Someone wants to take back what your agent made.");
  await expect(need).toContainText("These are the hours of the old shop.");
  await need.getByRole("link", { name: "Review", exact: true }).click();
  await expect(page).toHaveURL(new RegExp(`pulls/${back}`));
  const what = page.locator("p").filter({ hasText: "Takes back" });
  await expect(what).toContainText(title);
  await expect(what).toContainText("Jasper one");
  await expect(page.getByText("These are the hours of the old shop.")).toBeVisible();
  await page.getByRole("button", { name: "Approve" }).click();
  const approving = page.getByRole("dialog", { name: "Approve" });
  await expect(approving).toContainText("This takes an earlier change back, line for line");
  await approving.getByRole("button", { name: "Approve" }).click();
  await expect(approving).toHaveCount(0);
  // The request is settled, so it leaves the Inbox.
  await open(page, "home");
  await expect(page.getByRole("link", { name: `Revert: ${title}` })).toHaveCount(0);
  // Once it is merged, the history says so, and not that it was proposed.
  await boss.use("pulls_merge", { pull: back, head: (await boss.use("pulls_get", { pull: back })).pull.head });
  await open(page, `pulls/${pull.id}/history`);
  await expect(page.getByText("took it back:")).toBeVisible();
  await open(page, `agents/a/${agent.id}`);
  await expect(came).toContainText("Taken back");
  await context.close();
});

test("all that is taken back at once is one decision", async ({ browser, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { handle: "coral-yard", name: "Coral yard", visibility: "organization" });
  const [person, other] = [await member(browser, "Cleo Coral"), await member(browser, "Carl Coral")];
  const code = await Code.create(boss, "coral-pages", { "a.md": "A\n" });
  for (const p of [person, other]) {
    await boss.use("access_give", { place: "team:coral-yard", to: { member: p.id }, level: "manage" });
    await boss.use("access_give", { place: `repo:${code.id}`, to: { member: p.id }, level: "write" });
  }
  const agent = await Agent.join(request, "Coral one", "coral-yard");
  await boss.use("access_give", { place: `repo:${code.id}`, to: { member: agent.id }, level: "write" });
  await boss.use("access_set_sponsor", { agent: agent.id, sponsor: { member: person.id } });
  const titles = ["Print coral prices", "Print coral hours", "Print the coral menu"];
  // The menu is on the line that the hours wrote.
  const files = [{ "prices.md": "In dollars\n" }, { "hours.md": "Nine to five\n" }, { "hours.md": "Nine to five, with a menu\n" }];
  for (const [n, title] of titles.entries()) {
    code.fetch();
    const head = code.push(`page-${n}`, files[n]!, title, "origin/main", { token: agent.token, email: "coral@example.com" });
    const { pull } = await agent.use("pulls_create", { repo: code.id, branch: `page-${n}`, title, description: "As asked.", unsure: {} });
    await boss.use("pulls_merge", { pull: pull.id, head });
  }

  // Someone else takes all of it back on the page of the agent.
  const theirs = await browser.newContext({ baseURL: process.env.E2E_URL! });
  await theirs.addCookies(other.cookies);
  const at = await theirs.newPage();
  await open(at, `agents/a/${agent.id}`);
  await at.getByRole("button", { name: "Take back" }).click();
  const dialog = at.getByRole("dialog");
  await dialog.getByRole("checkbox", { name: "All 3" }).check();
  await dialog.getByRole("textbox", { name: "Why" }).fill("We do not sell in dollars.");
  await dialog.getByRole("button", { name: "Take back 3" }).click();
  await expect(dialog.getByRole("link", { name: `Revert: ${titles[0]}` })).toBeVisible();
  await theirs.close();

  const context = await browser.newContext({ baseURL: process.env.E2E_URL!, viewport: { width: 390, height: 844 } });
  await context.addCookies(person.cookies);
  const page = await context.newPage();
  await open(page, "home");
  const line = "Carl Coral wants to take back 3 changes by Coral one";
  await page.getByRole("link", { name: line }).click();
  const need = page.getByRole("article", { name: line });
  await expect(need.getByText("We do not sell in dollars.")).toHaveCount(1);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  // The hours cannot go while the menu stays, so they are chosen and left out together.
  const box = (title: string | undefined) => need.getByRole("checkbox", { name: `Revert: ${title}` });
  await expect(need.getByText(`Only together with Revert: ${titles[2]}`)).toBeVisible();
  await box(titles[2]).uncheck();
  await expect(box(titles[1])).not.toBeChecked();
  await box(titles[1]).check();
  await expect(box(titles[2])).toBeChecked();
  // To keep the menu keeps the hours too. The hours can be kept alone.
  await box(titles[0]).uncheck();
  await box(titles[1]).uncheck();
  await need.getByRole("button", { name: "Ask to keep them" }).click();
  await expect(box(titles[1])).toBeChecked();
  await expect(need.getByText(`Only together with Revert: ${titles[1]}`)).toBeVisible();
  await box(titles[2]).uncheck();
  await expect(box(titles[1])).toBeChecked();
  await need.getByRole("button", { name: "Cancel" }).click();
  await expect(box(titles[2])).toBeChecked();
  await box(titles[0]).check();
  // One of them may stay, so it is left out.
  await box(titles[1]).uncheck();
  await need.getByRole("button", { name: "Approve 2" }).click();
  await expect(page.getByText("2 approved")).toBeVisible();
  // That one waits by itself then.
  await page.setViewportSize({ width: 1280, height: 800 });
  await open(page, "home");
  await expect(page.getByRole("link", { name: line })).toHaveCount(0);
  await expect(page.getByRole("link", { name: /^Revert:/ })).toHaveCount(1);
  await expect(page.getByRole("link", { name: `Revert: ${titles[1]}` })).toBeVisible();
  await context.close();
});
