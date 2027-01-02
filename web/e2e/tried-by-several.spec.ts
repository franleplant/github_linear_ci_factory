import { expect, test } from "./film";
import { member } from "./person";
import { Agent, open } from "./product";

test.use({ video: "off", full: false });

test("a ticket at which several agents stopped says so, until a person says what is missing", async ({ request, browser }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { handle: "opal-yard", name: "Opal yard" });
  const person = await member(browser, "Olive Opal");
  await boss.use("access_give", { place: "team:opal-yard", to: { member: person.id }, level: "manage" });
  const goal = (await boss.use("projects_create", { name: "Opals by phone", teams: ["opal-yard"], lead: person.id })).id as string;
  const ticket = (await boss.use("tickets_create", { team: "opal-yard", title: "Take opal orders by phone", description: "Customers call on Sundays.", project: goal, unrelated: true })).id as string;
  let last = "";
  for (const [name, findings] of [["Opal ash", "The phone service wants a contract first."], ["Opal beech", "Calls are refused with 403."]] as const) {
    const agent = await Agent.join(request, name, "opal-yard");
    last = agent.id;
    await boss.use("tickets_give", { ticket, agent: agent.id });
    const { epoch } = (await agent.use("tickets_claim", { ticket })).hold;
    await agent.use("tickets_note", { ticket, epoch, findings });
    await agent.use("tickets_release", { ticket, epoch });
  }
  await Agent.join(request, "Opal cherry", "opal-yard");

  const context = await browser.newContext({ baseURL: process.env.E2E_URL! });
  await context.addCookies(person.cookies);
  const page = await context.newPage();
  // It is not proposed to the third one without a person who agrees.
  const giving = page.getByRole("dialog", { name: "Give out tickets" });
  const row = giving.getByRole("listitem");
  await open(page, `plans/p/${goal}`);
  await page.getByRole("button", { name: "Give out tickets" }).click();
  await expect(row).toContainText("2 agents stopped at it one after the other.");
  await expect(row).toContainText("Calls are refused with 403.");
  await expect(row.getByRole("checkbox")).not.toBeChecked();
  await row.getByRole("link", { name: "Say what is missing" }).click();

  // On the ticket stands who they were, and the one step that helps the next one.
  const before = page.getByText("2 agents stopped at this, one after the other");
  await expect(before).toBeVisible();
  const who = page.getByText("Opal ash", { exact: true }).first();
  await expect(who).toBeVisible();
  // Each with its reason, so that nobody has to look for what to answer.
  await expect(page.getByRole("listitem").filter({ hasText: "Opal ash" }).getByText("The phone service wants a contract first.").first()).toBeVisible();
  await expect(page.getByRole("listitem").filter({ hasText: "Opal beech" }).getByText("Calls are refused with 403.").first()).toBeVisible();
  // That the last of them stopped says nothing more.
  await expect(page.getByText("The agent stopped before this was finished")).toHaveCount(0);
  await page.getByRole("button", { name: "Say what is missing" }).click();
  await page.getByRole("textbox", { name: "What the next one has to know" }).fill("The contract is signed. Use the new key.");
  await page.getByRole("button", { name: "Say it" }).click();
  await expect(page.getByText("The contract is signed. Use the new key.")).toBeVisible();
  await expect(before).toHaveCount(0);

  // The page of the agent keeps what it gave up, with its reason.
  await open(page, `agents/a/${last}`);
  const left = page.getByRole("list", { name: "What came of its work" }).getByRole("listitem");
  await expect(left).toContainText("Left unfinished");
  await expect(left).toContainText("Calls are refused with 403.");

  await open(page, `plans/p/${goal}`);
  await page.getByRole("button", { name: "Give out tickets" }).click();
  await expect(row.getByRole("checkbox")).toBeChecked();
  await context.close();
});
