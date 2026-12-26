// Someone in support, who never opens code: a customer asked for something, is it there already, who
// can let me in, and what is said once it is done (PLAN-17).
import { expect, test } from "./film";
import { member } from "./person";
import { Agent, open, signIn } from "./product";

test.use({ video: "off", full: false });

test("whoever talks with customers finds what is there, asks for what is not, and hears when it is done", async ({ page, request, browser }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Ferry desk", handle: "ferry-desk" });
  const there = await boss.use("tickets_create", { team: "ferry-desk", title: "Let guests swap their cabin on board", unrelated: true });
  await boss.use("tickets_claim", { ticket: there.id });
  await boss.use("tickets_finish", { ticket: there.id, anyway: "It is there since spring" });
  const support = await member(browser, "Runa Holm");
  await boss.use("access_give", { place: "team:ferry-desk", to: { member: support.id }, level: "write" });
  // The first customer makes the place that others are let in to.
  await boss.use("customers_save", { name: "Fjord Tours" });

  const hers = await browser.newContext();
  await hers.addCookies(support.cookies);
  const desk = await hers.newPage();
  const find = async (words: string) => {
    await desk.getByRole("button", { name: /^Find/ }).filter({ visible: true }).click();
    await desk.getByRole("combobox", { name: "Find, do or ask" }).fill(words);
  };

  // A page is found by what it is for, and says who can let someone in.
  await open(desk, "home");
  await find("feedback");
  await desk.getByRole("option", { name: "Customers", exact: true }).click();
  await expect(desk.getByText("You were not let in here")).toBeVisible();
  await expect(desk.locator("main").getByRole("button", { name: /^Message/ }).first()).toBeVisible();
  await boss.use("access_give", { place: "customers", to: { member: support.id }, level: "write" });

  await open(desk, "plans/customers");
  await desk.getByRole("button", { name: "New customer" }).click();
  await desk.getByRole("dialog").getByLabel("Name", { exact: true }).fill("Skerry Cruises");
  await desk.getByRole("dialog").getByRole("button", { name: "Add customer" }).click();
  await expect(desk.getByRole("heading", { name: "Skerry Cruises", level: 1 })).toBeVisible();
  const record = async (words: string) => {
    await desk.getByRole("button", { name: "Record a request" }).click();
    const form = desk.getByRole("dialog", { name: "Record a request" });
    await form.getByLabel("What they ask for").fill(words);
    await form.getByRole("button", { name: "Record", exact: true }).click();
    await expect(form).toHaveCount(0);
  };

  // It is there already. The form says so before a second one is made, and they can be told at once.
  await record("Can two of our guests change cabins during the trip?");
  await desk.getByRole("button", { name: "New ticket" }).click();
  const form = desk.getByRole("dialog", { name: "New ticket" });
  await expect(form.getByLabel(/^Description/)).toHaveValue("Can two of our guests change cabins during the trip?");
  await form.getByRole("textbox", { name: "Title" }).fill("Let guests swap a cabin");
  const same = form.getByRole("status").getByRole("listitem").filter({ hasText: "Let guests swap their cabin on board" });
  await expect(same).toContainText("Done");
  await same.getByRole("button", { name: /^Link to this one/ }).click();
  await expect(desk.getByLabel("Message to Skerry Cruises")).toHaveValue(/change cabins during the trip/);
  await desk.getByRole("button", { name: "I told them myself" }).click();
  await expect(desk.getByText("They were told")).toBeVisible();

  // This one is new. It is linked, and nobody typed the same twice.
  await record("Could the crew see our food allergies?");
  await desk.getByRole("button", { name: "New ticket" }).click();
  // Whoever is let in to several teams chooses, and the title they give is all that is missing.
  const team = form.getByLabel("Team", { exact: true });
  if (await team.count()) await team.selectOption({ label: "Ferry desk" });
  await form.getByRole("textbox", { name: "Title" }).fill("Show allergies to the galley");
  await form.getByRole("button", { name: "Create ticket" }).click();
  await desk.getByRole("main").getByRole("link", { name: "Show allergies to the galley" }).click();
  await expect(desk.getByRole("heading", { name: "1 customer wants this" })).toBeVisible();
  const id = desk.url().split("/").pop();
  await boss.use("tickets_claim", { ticket: id });
  await boss.use("tickets_finish", { ticket: id, anyway: "On board since today" });

  // Someone waits to hear of it, so it is not folded away.
  await open(desk, "home");
  await expect(desk.getByRole("heading", { name: "People wait for you" })).toBeVisible();
  await expect(desk.getByRole("link", { name: /Skerry Cruises/ }).first()).toBeVisible();

  // What was decided is written down from anywhere.
  await find("write down a decision");
  await desk.getByRole("option", { name: "New document", exact: true }).click();
  await expect(desk.getByRole("dialog", { name: "New document" }).getByLabel("Title")).toBeVisible();
  await hers.close();

  // Whoever begins a ticket on their own is told of one like it too.
  await signIn(page);
  await open(page, "tickets/ferry-desk");
  await page.getByRole("button", { name: "New ticket" }).first().click();
  const mine = page.getByRole("dialog", { name: "New ticket" });
  await mine.getByRole("textbox", { name: "Title" }).fill("Swap a cabin on board");
  await expect(mine.getByRole("status")).toContainText("Let guests swap their cabin on board");
  await mine.getByRole("textbox", { name: "Title" }).fill("Paint the funnel green");
  await expect(mine.getByRole("status")).not.toContainText("cabin");
});
