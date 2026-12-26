// The owner at the end of a week, with little time: what did it cost, what came of it, someone left,
// and the others want to know (ACC-5, CI-18, FAC-36, NAV-7, NAV-13).
import { expect, test } from "./film";
import { member } from "./person";
import { Agent, open, org, signIn } from "./product";

test.use({ video: "off", full: false });

test("the owner sees what came of a week, hands over the agents of someone who leaves, and writes a report", async ({ page, request, browser, baseURL }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Harbour watch", handle: "harbour-watch" });
  const gone = await member(browser, "Edda Falk");
  const stays = await member(browser, "Bruno Keller");
  await boss.use("access_give", { place: "team:harbour-watch", to: { member: gone.id }, level: "manage" });
  await boss.use("access_give", { place: "team:harbour-watch", to: { member: stays.id }, level: "write" });
  const hers = await browser.newContext({ baseURL: baseURL ?? "" });
  await hers.addCookies(gone.cookies);
  const text = `name = "Count the ships"\non = [{ by_hand = true }]\n[[steps]]\nid = "count"\nrun = "echo 3"\n`;
  const saved = await hers.request.post(`/api/v1/${org}/workflows.save`, { data: { place: "team:harbour-watch", text, on: true } });
  expect(saved.ok(), await saved.text()).toBe(true);
  await hers.close();
  const keeper = await Agent.join(request, "Lamp keeper", "harbour-watch");
  const ticket = await boss.use("tickets_create", { team: "harbour-watch", title: "Trim the great lamp", unrelated: true });
  await keeper.use("tickets_claim", { ticket: ticket.id });
  await boss.use("tickets_finish", { ticket: ticket.id, anyway: "The lamp burns evenly" });
  const { items } = await boss.use("access_members", {});
  const agent = items.find((x: { name: string }) => x.name === "Lamp keeper");
  await boss.use("access_set_sponsor", { agent: agent.id, sponsor: { member: gone.id } });
  await boss.use("access_add_to_team", { team: "harbour-watch", member: agent.id });

  await signIn(page);
  const find = async (words: string) => {
    await page.getByRole("button", { name: /^Find/ }).filter({ visible: true }).click();
    await page.getByRole("combobox", { name: "Find, do or ask" }).fill(words);
  };

  // Each word finds its own, and nothing of the word before stays.
  await open(page, "home");
  await find("budget");
  await expect(page.getByRole("option", { name: /^Budget.*Of a team/ })).toBeVisible();
  await page.getByRole("combobox", { name: "Find, do or ask" }).fill("audit");
  await expect(page.getByRole("option", { name: "Audit log" })).toBeVisible();
  await expect(page.getByRole("option", { name: /^Budget/ })).toHaveCount(0);
  await page.keyboard.press("Escape");

  // What is not known is said beside the cost, and leads to what came of the work.
  await open(page, "workflows/usage");
  await expect(page.getByText(/what (it costs|they cost) is not known here/)).toBeVisible();
  await page.getByRole("link", { name: "What came of the work of all agents" }).click();
  const team = page.locator("details.roster-group").filter({ hasText: "Harbour watch" });
  await expect(team.locator("summary")).toContainText("1 ticket");
  await expect(team.locator("summary")).toContainText("Cost not known");

  // Someone leaves. Before it is done, it says what stops with them and offers who takes it over.
  await find("remove someone");
  await page.getByRole("option", { name: /^Members/ }).click();
  await page.getByRole("link", { name: "Edda Falk" }).first().click();
  await page.getByRole("button", { name: "Details" }).click();
  await page.getByRole("button", { name: "Remove from organization" }).click();
  const leave = page.getByRole("alertdialog");
  await expect(leave).toContainText("Edda Falk answers for 1 agent. It stops, unless someone else answers for it from now on.");
  await expect(leave).toContainText("1 workflow of theirs stops too.");
  await leave.getByRole("combobox", { name: "Who answers for them from now on" }).fill("Bruno");
  await page.getByRole("option", { name: "Bruno Keller" }).click();
  await leave.getByRole("button", { name: "Remove from organization" }).click();
  // What stopped with her is on the same page, and goes on with one press.
  const stopped = page.locator("section").filter({ has: page.getByRole("heading", { name: "Workflows that stopped with them", level: 2 }) }).last();
  await expect(stopped.getByRole("link", { name: "Count the ships" })).toBeVisible();
  await stopped.getByRole("button", { name: "Take over all" }).click();
  await expect(stopped).toHaveCount(0);
  const flow = (await boss.use("workflows_list", { place: "team:harbour-watch" })).items[0];
  expect([flow.name, flow.status, flow.owner === gone.id]).toEqual(["Count the ships", "on", false]);
  const now = await boss.use("access_member", { member: agent.id });
  expect(now.member.sponsor).toEqual({ member: stays.id });
  expect(now.paused).toBe(false);

  // Later all agents of someone go to a team at once, without anybody leaving.
  await open(page, `members/m/${stays.id}`);
  await page.getByRole("button", { name: "Hand over agents" }).click();
  const over = page.getByRole("dialog", { name: "Hand over agents" });
  await over.getByRole("combobox", { name: "Who answers for them from now on" }).fill("Harbour watch");
  await page.getByRole("option", { name: /^Harbour watch/ }).click();
  await over.getByRole("button", { name: "Hand over" }).click();
  await expect(over).toHaveCount(0);
  expect((await boss.use("access_member", { member: agent.id })).member.sponsor).toEqual({ team: "harbour-watch" });

  // A rule begins from the page of all rules.
  await open(page, "agents/rules");
  await page.getByRole("button", { name: "New rule" }).click();
  await page.getByRole("menuitem", { name: "What they may spend" }).click();
  await page.getByRole("button", { name: "Set budget" }).click();
  const budget = page.getByRole("dialog", { name: "Set budget" });
  await expect(budget.getByText(/In the last 30 days .* was spent/)).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(budget).toHaveCount(0);

  // What happened becomes a text that others can read and add to.
  await find("what did the agents do this week");
  await page.getByRole("option", { name: "Since you were away" }).click();
  await page.getByRole("link", { name: "A week ago" }).click();
  await page.getByRole("button", { name: "Write a report" }).click();
  const report = page.getByRole("dialog", { name: "Write a report" });
  await report.getByLabel("Title").fill("The week at the harbour");
  await report.getByLabel("Who reads it").selectOption({ label: "Harbour watch" });
  await report.getByRole("button", { name: "Write it" }).click();
  await expect(page.getByRole("heading", { name: "The week at the harbour", level: 1 })).toBeVisible();
  await expect(page.getByText(/Work that Plumbline ran cost/)).toBeVisible();
  // The list says who it is for by the team's name, whole, also where its address has a hyphen.
  await open(page, "docs");
  await expect(page.getByRole("listitem").filter({ hasText: "The week at the harbour" })).toContainText("Harbour watch");
});
