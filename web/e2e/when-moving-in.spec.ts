// It makes a team, so it runs after tickets.spec.ts, which shows an organization that has none.
import { expect, look, say, test } from "./film";
import { Agent, goTo, org, signIn } from "./product";

type Issue = Record<string, unknown>;
const issue = (id: string, title: string, more: Issue = {}): Issue => ({
  id,
  title,
  status: "open",
  priority: 2,
  issue_type: "task",
  created_by: "marta",
  created_at: "2026-02-03T09:00:00Z",
  updated_at: "2026-02-03T09:00:00Z",
  ...more,
});
const needs = (id: string, on: string, type: string) => ({ issue_id: id, depends_on_id: on, type, created_at: "2026-02-03T09:00:00Z" });
const before: Issue[] = [
  issue("bk-1", "Bake bread to order", { priority: 1, issue_type: "feature", description: "Needs the oven plan from bk-2.", dependencies: [needs("bk-1", "bk-2", "blocks")] }),
  issue("bk-2", "Plan the ovens", {
    created_by: "otto",
    comments: [{ id: 1, author: "marta", text: "Two ovens are enough until bk-1 is live.", created_at: "2026-02-04T09:00:00Z" }],
  }),
  issue("bk-3", "Choose a flour mill", { status: "closed", closed_at: "2026-02-10T09:00:00Z", close_reason: "We took the one in the valley" }),
  issue("bk-4", "Steps for a new shop", { is_template: true }),
];
const after: Issue[] = [
  issue("bk-1", "Bake bread to order, also online", { priority: 1, issue_type: "feature", description: "Needs the oven plan from bk-2.", dependencies: [needs("bk-1", "bk-2", "blocks")] }),
  { ...before[1], status: "closed", closed_at: "2026-02-12T09:00:00Z" },
  before[2] as Issue,
  issue("bk-5", "Print the price list"),
];
const file = (name: string, issues: Issue[]) => ({ name, mimeType: "application/x-ndjson", buffer: Buffer.from(issues.map((i) => JSON.stringify(i)).join("\n")) });

test("a team brings its tickets, and goes on using both for a while", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { handle: "bakery", name: "Bakery" });
  await owner.use("access_add_member", { name: "Marta Roth", kind: "person" });
  await signIn(page);

  await say(page, "The bakery kept its tickets in Beads. Sam brings them here.");
  await goTo(page, "Imports");
  await page.getByRole("button", { name: "New import" }).click();
  const form = page.getByRole("dialog");
  await form.getByLabel("From").selectOption({ label: "Beads" });
  await form.getByLabel("File", { exact: true }).setInputFiles(file("bakery.jsonl", before));
  await expect(form.getByText("bakery.jsonl")).toBeVisible();
  await form.getByLabel("Into the team").selectOption({ label: "Bakery" });
  await form.getByRole("button", { name: "Read import" }).click();

  await expect(page.getByText("Ready to look at").first()).toBeVisible();
  await say(page, "So far it was only read. This is what it found.");
  await expect(page.getByRole("list", { name: "What was found" }).getByText("Plan the ovens", { exact: true })).toBeVisible();
  await page.getByRole("link", { name: /^Not imported/ }).click();
  await say(page, "What cannot come along is listed, with the reason and what to do instead.");
  await expect(page.getByText("It is a template and not work to do.")).toBeVisible();

  await page.getByRole("link", { name: "People", exact: true }).click();
  await say(page, "Marta is a member here, but Beads does not know her address. Sam says who she is.");
  await page.getByRole("listitem").filter({ hasText: "marta" }).getByRole("button", { name: "Match" }).click();
  await page.getByRole("dialog").getByLabel("Who is marta here?").selectOption({ label: "Marta Roth" });
  await page.getByRole("dialog").getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("list", { name: "People" }).getByText("Marta Roth")).toBeVisible();

  await say(page, "Now they are written. Nobody is notified about old tickets.");
  await page.getByRole("button", { name: "Import", exact: true }).click();
  await expect(page.getByText("Imported", { exact: true }).first()).toBeVisible();
  const import_ = page.url();
  await page.getByRole("link", { name: "What was found" }).click();
  await look(page);

  const found = await owner.use("tickets_list", { team: "bakery" });
  const bread = found.items.find((x: { title: string }) => x.title === "Bake bread to order");
  await page.goto(`/${org}/at/ticket:${bread.id}`);
  await expect(page.getByRole("heading", { name: "Bake bread to order" })).toBeVisible();
  await say(page, "The ticket has its author, its date, and what it waits for. The mention of the other ticket is a link.");
  await page.screenshot({ path: "../evidence-out/imported-ticket.png", fullPage: true });

  await say(page, "The team goes on for a week in both places. Here, someone renames the ticket.");
  await owner.use("tickets_update", { ticket: bread.id, title: "Bake bread to order, for pickup" });
  await expect(page.getByRole("heading", { name: "Bake bread to order, for pickup" })).toBeVisible();

  await page.goto(import_);
  await say(page, "Then Sam imports a new export, to pick up what changed there.");
  await page.getByRole("button", { name: "Repeat", exact: true }).click();
  await page.getByRole("dialog").getByLabel("New export").setInputFiles(file("bakery-later.jsonl", after));
  await expect(page.getByRole("dialog").getByText("bakery-later.jsonl")).toBeVisible();
  await page.getByRole("dialog").getByRole("button", { name: "Read again" }).click();
  await expect(page.getByText("Ready to look at").first()).toBeVisible();
  await page.getByRole("button", { name: "Import", exact: true }).click();
  await expect(page.getByText("Imported", { exact: true }).first()).toBeVisible();
  const tickets = page.getByRole("row", { name: /^Tickets/ });
  await expect(tickets).toHaveText("Tickets4110");
  await say(page, "One ticket is new and one changed. Nothing was added twice.");

  await page.getByRole("link", { name: /^Conflicts/ }).click();
  await say(page, "The title was changed in both places. It stays as it is here until Sam decides.");
  await page.screenshot({ path: "../evidence-out/import-conflict.png", fullPage: true });
  await page.getByRole("button", { name: "Keep ours" }).click();
  await expect(page.getByText("Nothing was changed on both sides.")).toBeVisible();
  const now = await owner.use("tickets_list", { team: "bakery" });
  expect(now.items.map((x: { title: string }) => x.title).sort()).toEqual(["Bake bread to order, for pickup", "Print the price list"]);
});
