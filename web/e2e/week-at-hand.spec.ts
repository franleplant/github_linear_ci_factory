// The owner at the end of a week, with little time: what did it cost, what came of it, someone left,
// and the others want to know (ACC-5, CI-18, FAC-36, NAV-7, NAV-13).
import { expect, test } from "./film";
import { member } from "./person";
import { Agent, open, signIn } from "./product";

test.use({ video: "off", full: false });

test("the owner sees what came of a week, hands over the agents of someone who leaves, and writes a report", async ({ page, request, browser }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Harbour watch", handle: "harbour-watch" });
  const gone = await member(browser, "Edda Falk");
  const stays = await member(browser, "Bruno Keller");
  for (const m of [gone, stays]) await boss.use("access_give", { place: "team:harbour-watch", to: { member: m.id }, level: "write" });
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
  await leave.getByRole("combobox", { name: "Who answers for them from now on" }).fill("Bruno");
  await page.getByRole("option", { name: "Bruno Keller" }).click();
  await leave.getByRole("button", { name: "Remove from organization" }).click();
  await expect(page.getByRole("heading", { name: "Members", level: 1 })).toBeVisible();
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
  await expect(page.getByText(/In the last 30 days .* was spent/)).toBeVisible();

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
});
