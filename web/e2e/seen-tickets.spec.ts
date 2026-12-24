import { expect, look, say, test } from "./film";
import { Agent, open, signIn } from "./product";

test("what an agent finds is linked to where it was, its small steps stay out of the way, and a ticket keeps its address", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Bakery", handle: "bakery", visibility: "organization" });
  await boss.use("access_create_team", { name: "Deliveries", handle: "deliveries", visibility: "organization" });
  const agent = await Agent.join(request, "Crumb", "bakery");
  const { id: oven } = await boss.use("tickets_create", { team: "bakery", title: "The oven is late every morning" });
  await agent.use("tickets_claim", { ticket: oven });

  await signIn(page);
  await open(page, `tickets/t/${oven}`);
  await say(page, "Crumb, an agent, works on this ticket. On the way it notices something else, and opens a ticket for it.");
  await agent.use("tickets_create", { team: "bakery", title: "The door of the cold room does not close" });
  const found = page.getByRole("list", { name: "Found while working on this" });
  await expect(found.getByRole("link", { name: /The door of the cold room/ })).toBeVisible();
  await found.scrollIntoViewIfNeeded();
  await say(page, "Nobody had to link the two. This page says what was found here.");
  await found.getByRole("link", { name: /The door of the cold room/ }).click();
  await expect(page.getByRole("heading", { name: "The door of the cold room does not close", level: 1 })).toBeVisible();
  const from = page.getByRole("list", { name: "Was found while working on" });
  await expect(from.getByRole("link", { name: /The oven is late/ })).toBeVisible();
  await say(page, "And the new one says where it was found.");
  const door = page.url();

  await say(page, "The door is a matter for the team that drives. Sam gives the ticket to them.");
  await page.getByRole("button", { name: "Move to another team" }).click();
  await page.getByRole("dialog").getByRole("combobox", { name: "Team" }).selectOption("Deliveries");
  await page.getByRole("dialog").getByRole("button", { name: "Move", exact: true }).click();
  await expect(page.locator(".fact-list")).toContainText("Deliveries");
  await expect(page.getByText("Sam moved it from Bakery to Deliveries")).toHaveCount(1);
  await page.goto(door);
  await expect(page.getByRole("heading", { name: "The door of the cold room does not close", level: 1 })).toBeVisible();
  await expect(page.locator(".fact-list")).toContainText("Deliveries");
  await say(page, "It keeps its short name and its address, so links to it go on working.");

  const { id: step } = await agent.use("tickets_create", { team: "bakery", title: "Measure how long the oven heats", parent: oven, temporary_hours: 2 });
  await open(page, `tickets/bakery`);
  await expect(page.getByRole("link", { name: /The oven is late/ })).toBeVisible();
  await expect(page.getByRole("link", { name: /Measure how long the oven heats/ })).toHaveCount(0);
  await say(page, "Crumb splits its work into small steps for itself. They are not in the list of the team, where they would only be in the way.");
  await page.getByRole("link", { name: /The oven is late/ }).click();
  await page.getByRole("list", { name: "Parts" }).getByRole("link", { name: /Measure how long/ }).click();
  await expect(page.getByText(/Temporary, gone in/)).toBeVisible();
  expect(page.url()).toContain(step);
  await say(page, "On the ticket itself they can be seen. This one is temporary: in two hours it is gone, and what it found stays with the ticket.");
  await look(page);
});
