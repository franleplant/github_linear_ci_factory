import { expect, look, say, test } from "./film";
import { open, signIn } from "./product";
import { shop } from "./shop";

test("a merge does not finish a ticket until someone accepted what shows that it works", { tag: "@film" }, async ({ page, request }) => {
  const { shop: made, link, boss } = await shop(page, request, "parts");
  await boss.use("access_create_team", { handle: "till", name: "Till" });
  const ticket = await boss.use("tickets_create", {
    team: "till",
    title: "Give back a part of an order",
    description: "Customers often return one thing out of several.",
    criteria: ["However often parts are given back, the total stays at or below what was paid."],
    proof: "accepted",
  });
  await boss.use("access_give", { place: "team:till", to: { member: made.ada.id }, level: "write" });
  const criterion = page.getByRole("listitem").filter({ hasText: "However often parts are given back" }).first();
  await signIn(page);
  await open(page, `tickets/t/${ticket.id}`);
  await say(page, "This ticket says what has to be true. Someone who did not write the change has to accept what shows it.");
  await expect(criterion.getByText("No evidence")).toBeVisible();

  await made.ada.use("tickets_claim", { ticket: ticket.id });
  const head = made.push("second", "refund-a-part", "Give back a part of an order");
  const { pull } = await made.ada.use("pulls_create", { unsure: {}, repo: made.repo, branch: "refund-a-part", title: "Give back a part of an order", closes: [ticket.id] });
  await link(`${ticket.id}-${ticket.criteria[0].id}`, "cargo test/refund::the_code_does_what_the_proved_rule_says", "For every list of amounts tried, the code gives back what the proved rule allows, and no more.");
  await boss.use("pulls_merge", { pull: pull.id, head });
  await expect(page.getByText("Merged", { exact: true }).first()).toBeVisible();
  await expect(criterion.getByText("No evidence")).toBeVisible();
  await expect(page.getByText("The code is merged.")).toBeVisible();
  await say(page, "The change is merged. The ticket is still open, because nothing shows yet that it works.");
  await look(page);

  await made.submit("second", head);
  await expect(criterion.getByText("Supported", { exact: true })).toBeVisible();
  await say(page, "Now the tests have run on it. They support what the ticket asks for, but nobody has looked at them.");
  await page.screenshot({ path: "../evidence-out/tickets-evidence.png", fullPage: true });

  await page.getByRole("link", { name: /However often parts are given back/ }).click();
  await page.getByRole("button", { name: "Confirm that it fits" }).first().click();
  await expect(page.getByText("Fit confirmed")).toBeVisible();
  await say(page, "Sam compares the words with what was tested, and accepts that they mean the same.");
  await page.goBack();
  await expect(criterion.getByText("Supported, reviewed")).toBeVisible();
  await expect(page.getByRole("button", { name: "Reopen" })).toBeVisible();
  await say(page, "That finished the ticket. Nobody had to close it.");
  await look(page);
});

test("a ticket shows all that came of it, and a document follows the pull request it names", async ({ page, request }) => {
  const { shop: made, boss } = await shop(page, request, "follows");
  await boss.use("access_create_team", { handle: "post", name: "Post" });
  const text = `name = "Greet"
on = [{ event = "ticket.created" }]
[[steps]]
id = "greet"
act = { op = "chat.post", input = { conversation = "ticket:{{ event.data.ticket }}", text = "Someone will look at this today." } }
`;
  const { id: workflow } = await boss.use("workflows_save", { place: "team:post", text });
  await boss.use("workflows_turn_on", { workflow });
  const first = await boss.use("tickets_create", { team: "post", title: "Print larger labels" });
  const ticket = await boss.use("tickets_create", {
    team: "post",
    title: "Give back a part of an order",
    criteria: ["The page says how much was kept"],
    estimate: 2,
    labels: ["refunds"],
    blocked_by: [first.id],
  });
  const head = made.push("second", "refund-a-part", "Give back a part of an order");
  const { pull } = await boss.use("pulls_create", { unsure: {}, repo: made.repo, branch: "refund-a-part", title: "Pay back a part", description: "Why.", closes: [ticket.id] });
  await boss.use("tickets_cancel", { ticket: first.id, reason: "The labels are fine." });
  const doc = await boss.use("documents_create", { title: "Refunds", team: "post", text: `# Refunds\n\nThis is built in #${pull.id} and asked for in #${ticket.id}.\n` });

  await signIn(page);
  await open(page, `tickets/t/${ticket.id}`);
  const main = page.locator("#main");
  await expect(main.getByText("The page says how much was kept").first()).toBeVisible();
  await expect(main.getByText("refunds").first()).toBeVisible();
  await expect(main.getByRole("link", { name: /Print larger labels/ }).first()).toBeVisible();
  await expect(main.getByRole("link", { name: /Pay back a part/ }).first()).toBeVisible();
  await expect(main.getByRole("link", { name: "Greet" })).toBeVisible();
  await expect(main.getByText("Someone will look at this today.")).toBeVisible();
  for (const part of ["Evidence", "History", "Discussion"]) await expect(main.getByRole("heading", { name: part, level: 2 })).toBeVisible();
  await page.screenshot({ path: "../evidence-out/tickets-whole.png", fullPage: true });

  await open(page, `docs/d/${doc.id}`);
  const named = main.getByRole("link", { name: /Pay back a part/ });
  await expect(named).toContainText("In review");
  await boss.use("pulls_merge", { pull: pull.id, head });
  await expect(named).toContainText("Merged");
  await expect(main.getByRole("link", { name: /Give back a part of an order/ })).toContainText("Done");
  await page.screenshot({ path: "../evidence-out/document-follows.png", fullPage: true });
});

test("a team adds fields of its own, and its tickets have them from then on", async ({ page, request }) => {
  const { boss } = await shop(page, request, "fields");
  await boss.use("access_create_team", { handle: "pressing", name: "Press" });
  await signIn(page);
  await open(page, "tickets/pressing/workflow");
  const main = page.locator("#main");
  const dialog = page.getByRole("dialog");
  await main.getByRole("button", { name: "Change fields" }).click();
  const own = [
    ["Paper", "One of a few", "Matte, Glossy"],
    ["Weight in kilos", "Number", ""],
    ["Needs a proof print", "Yes or no", ""],
    ["Printed by", "Member", ""],
  ] as const;
  for (const [i, [name, holds, choices]] of own.entries()) {
    await dialog.getByRole("button", { name: "Add a field" }).click();
    await dialog.getByLabel(`Field ${i + 1}`, { exact: true }).fill(name);
    await dialog.getByLabel("Holds").nth(i).selectOption({ label: holds });
    if (choices) await dialog.getByLabel("Choices").nth(i).fill(choices);
  }
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(dialog).toBeHidden();

  await open(page, "tickets/pressing");
  await main.getByRole("button", { name: "New ticket" }).first().click();
  await dialog.getByLabel("Title").fill("Print the spring poster");
  await dialog.getByLabel("Paper").selectOption("Glossy");
  await dialog.getByLabel("Weight in kilos").fill("2.5");
  await dialog.getByLabel("Needs a proof print").selectOption("No");
  await dialog.getByLabel("Printed by").selectOption({ label: "Sam" });
  await dialog.getByRole("button", { name: "Create ticket" }).click();
  const fact = (name: string) => main.locator("dt", { hasText: name }).locator("+ dd");
  await expect(fact("Paper")).toHaveText("Glossy");
  await expect(fact("Weight in kilos")).toHaveText("2.5");
  await expect(fact("Needs a proof print")).toHaveText("No");
  await expect(fact("Printed by")).toContainText("Sam");

  // One is changed and one is emptied. The others stay as they are.
  await main.getByRole("button", { name: "Edit", exact: true }).click();
  await dialog.getByLabel("Paper").selectOption("Matte");
  await dialog.getByLabel("Weight in kilos").fill("");
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(fact("Paper")).toHaveText("Matte");
  await expect(fact("Weight in kilos")).toHaveCount(0);
  await expect(fact("Printed by")).toContainText("Sam");
  await expect(main.getByText("edited the paper and weight in kilos")).toBeVisible();
  await page.screenshot({ path: "../evidence-out/tickets-own-fields.png", fullPage: true });
});
