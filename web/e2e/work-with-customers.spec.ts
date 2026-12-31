import { expect, look, say, test } from "./film";
import { mail, member } from "./person";
import { Agent, open } from "./product";

test("a customer's wish is counted, and they hear when it is there", { tag: "@film" }, async ({ page, request, browser }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Quayside", handle: "quayside" });
  const agent = await Agent.join(request, "Skipper", "quayside");
  const wish = await boss.use("tickets_create", { team: "quayside", title: "Print a boarding pass", unrelated: true });
  const colleague = await member(browser, "Nadia Berg");
  await boss.use("access_give", { place: "team:quayside", to: { member: colleague.id }, level: "read" });

  // Someone with nothing else to do: what comes last does not show among the first fifty things in an inbox.
  const keeper = await member(browser, "Edda Lindqvist");
  await boss.use("access_give", { place: "team:quayside", to: { member: keeper.id }, level: "write" });
  // Whoever administers begins, because the place for customers is there from the first one on.
  await boss.use("customers_save", { name: "Quayside tours" });
  await boss.use("access_give", { place: "customers", to: { member: keeper.id }, level: "write" });
  await page.context().addCookies(keeper.cookies);
  await open(page, "plans/customers");
  await say(page, "Customers are kept apart from tickets. Only those who were let in see who they are.");
  await page.getByRole("button", { name: "New customer" }).click();
  const added = page.getByRole("dialog", { name: "New customer" });
  await added.getByLabel("Name", { exact: true }).fill("Northwind Ferries");
  await added.getByLabel("Email address").fill("orders@northwind.example");
  await added.getByRole("button", { name: "Add customer" }).click();
  await expect(page.getByRole("heading", { name: "Northwind Ferries", level: 1 })).toBeVisible();

  await open(page, `tickets/t/${wish.id}`);
  await say(page, "They asked on the phone for something that there is a ticket for already.");
  await page.getByRole("button", { name: "Record a request" }).click();
  const asked = page.getByRole("dialog", { name: "Record a request" });
  // It is chosen already where there is only one.
  await asked.getByLabel("Customer", { exact: true }).selectOption({ label: "Northwind Ferries" });
  await asked.getByLabel("What they ask for").fill("Our guests have no phone at hand when they board. Can they print it?");
  await asked.getByLabel("How much it matters to them").selectOption("blocking");
  await asked.getByRole("button", { name: "Record", exact: true }).click();
  const wanted = page.locator("section").filter({ has: page.getByRole("heading", { name: "1 customer wants this" }) });
  await expect(wanted).toContainText("Northwind Ferries");
  await expect(wanted).toContainText("They cannot go on without it");
  await say(page, "The ticket now says how many customers want it, and why.");
  await page.screenshot({ path: "../evidence-out/customers-ticket.png", fullPage: true });

  const other = await browser.newContext();
  await other.addCookies(colleague.cookies);
  const theirs = await other.newPage();
  await open(theirs, `tickets/t/${wish.id}`);
  await expect(theirs.getByRole("heading", { name: "1 customer wants this" })).toBeVisible();
  await expect(theirs.getByText("Who they are is shown to those who may see customers.")).toBeVisible();
  await expect(theirs.getByText("Northwind")).toHaveCount(0);
  await other.close();

  await open(page, "tickets/quayside?sort=wanted");
  await expect(page.getByRole("link", { name: /Print a boarding pass/ })).toBeVisible();
  await expect(page.getByText("1 customer wants it")).toBeVisible();
  await say(page, "Lists show it too, and can be sorted by what most customers want.");

  await open(page, "plans/customers");
  const stuck = page.getByRole("listitem").filter({ hasText: "Northwind Ferries" });
  await expect(stuck).toContainText("1 open request");
  await expect(stuck).toContainText("Cannot go on without 1 of them");
  const most = page.locator("section").filter({ has: page.getByRole("heading", { name: "What most of them want" }) });
  await expect(most.getByRole("link", { name: /Print a boarding pass/ })).toBeVisible();
  await say(page, "Customers say who is stuck, and what most of them want.");

  await agent.use("tickets_claim", { ticket: wish.id });
  await boss.use("tickets_finish", { ticket: wish.id, anyway: "It is in the app since today" });
  await open(page, "home");
  await page.getByRole("link", { name: /Northwind Ferries/ }).first().click();
  await expect(page.getByText("It is there now.").first()).toBeVisible();
  await say(page, "The work is done, so a message to the customer waits for whoever is in touch with them.");
  await page.screenshot({ path: "../evidence-out/customers-now.png", fullPage: true });

  await open(page, "plans/customers");
  await page.getByRole("link", { name: /Northwind Ferries/ }).click();
  const text = page.getByLabel("Message to Northwind Ferries");
  await expect(text).toHaveValue(/no phone at hand/);
  await text.fill("Hello,\n\nyour guests can print their boarding pass from today on.\n\nEdda");
  await say(page, "Edda puts it in their own words. Nothing goes out until they send it.");
  await page.screenshot({ path: "../evidence-out/customers-draft.png", fullPage: true });
  await look(page);
  await page.getByRole("button", { name: "Send to orders@northwind.example" }).click();
  await expect(page.getByText("Sent by email")).toBeVisible();
  expect((await mail("orders@northwind.example", /^News from/)).body).toContain("can print their boarding pass from today on");
  await say(page, "Now it is sent, and stays on record here.");
  await page.screenshot({ path: "../evidence-out/customers-sent.png", fullPage: true });
});
