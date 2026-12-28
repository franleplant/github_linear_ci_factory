import { expect, look, say, test } from "./film";
import { Agent, open, signIn } from "./product";

test("a person approves exactly one action of an agent, after reading what it would do", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { handle: "warranty", name: "Warranty" });
  const bot = await Agent.join(request, "Sorter", "warranty");
  const ticket = await owner.use("tickets_create", { team: "warranty", title: "Lamp hums after a week", unrelated: true });

  await signIn(page);
  await open(page, "agents/approvals");
  await say(page, "Some actions should not happen before a person has looked. Sam names one for the Warranty team.");
  await page.getByRole("button", { name: "Name actions" }).click();
  const form = page.getByRole("dialog");
  await form.getByLabel("Where").selectOption({ label: "Warranty" });
  if (await form.locator(".approval-single:not([open])").count()) await form.getByText("Single actions").click();
  await form.locator("summary", { hasText: /^Tickets/ }).click();
  await form.getByRole("checkbox", { name: "Edit ticket" }).check();
  await form.getByLabel("Why").fill("A customer's words were lost when a title was changed.");
  await look(page);
  await form.getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("region", { name: "Warranty" })).toContainText("Tickets: Edit ticket");
  await say(page, "It holds for agents and programs. Everyone who has to wait reads why.");
  await page.screenshot({ path: "../evidence-out/approvals-set.png", fullPage: true });

  const change = { ticket: ticket.id, title: "Transformer fault" };
  await expect(bot.use("tickets_update", change)).rejects.toThrow(/needs a person's approval.*A customer's words were lost/s);
  await page.getByRole("navigation", { name: "Main screens" }).getByRole("link", { name: /^Inbox/ }).click();
  await page.getByRole("link", { name: /Edit ticket: “Lamp hums after a week”/ }).click();
  await expect(page.locator(".home-open")).toContainText("Transformer fault");
  await expect(page.locator(".home-open")).toContainText("Now: Lamp hums after a week");
  await say(page, "An agent wants to change a ticket. Nothing has changed yet. Sam is asked, and sees exactly what it would become.");
  await page.screenshot({ path: "../evidence-out/approvals-now.png", fullPage: true });

  await open(page, "agents/approvals");
  await page.getByRole("list", { name: "Waiting for a person" }).getByRole("link", { name: "Edit ticket" }).click();
  const would = page.locator("section").filter({ has: page.getByRole("heading", { name: "What it would do" }) });
  await expect(would.getByRole("link", { name: /Lamp hums after a week/ })).toBeVisible();
  await expect(page.getByText("Transformer fault")).toBeVisible();
  await say(page, "This is exactly what it wants to do: which ticket, and which title. And why it had to wait.");
  await page.screenshot({ path: "../evidence-out/approvals-one.png", fullPage: true });
  const question = page.getByRole("group", { name: "Decision" });
  await question.getByRole("button", { name: /^Approve/ }).click();
  await expect(question).toContainText("Decided: Approve");
  await expect(page.getByText("Approved, not done yet")).toBeVisible();

  // Another title is another action.
  await expect(bot.use("tickets_update", { ...change, title: "Broken lamp" })).rejects.toThrow(/needs a person's approval/);
  await bot.use("tickets_update", change);
  await expect(page.getByText("Approved and done")).toBeVisible();
  await say(page, "The agent does it now, and only this. For another title, or the same once more, it has to ask again.");
  expect((await owner.use("tickets_get", { ticket: ticket.id })).ticket.title).toBe("Transformer fault");
  await look(page);
});
