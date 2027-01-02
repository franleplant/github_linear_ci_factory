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
  await context.close();
});
