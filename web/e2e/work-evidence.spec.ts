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
  const { pull } = await made.ada.use("pulls_create", { repo: made.repo, branch: "refund-a-part", title: "Give back a part of an order", closes: [ticket.id] });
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
  await page.getByRole("button", { name: "Accept match" }).first().click();
  await expect(page.getByText("Match accepted")).toBeVisible();
  await say(page, "Sam compares the words with what was tested, and accepts that they mean the same.");
  await page.goBack();
  await expect(criterion.getByText("Supported, reviewed")).toBeVisible();
  await expect(page.getByRole("button", { name: "Reopen" })).toBeVisible();
  await say(page, "That finished the ticket. Nobody had to close it.");
  await look(page);
});
