import { expect, test } from "@playwright/test";
import { Agent, open, signIn } from "./product";

test("a person plans work, and an agent claims and finishes it over MCP while they watch", async ({ page, request }) => {
  await signIn(page);
  await page.getByRole("button", { name: "Create the Core team" }).click();
  await expect(page.getByText("Nothing is ready")).toBeVisible();

  const add = async (title: string, description: string) => {
    await page.getByRole("navigation", { name: "Areas" }).getByRole("link", { name: "Tickets" }).click();
    await page.getByRole("button", { name: "New ticket" }).click();
    await page.getByRole("textbox", { name: "Title" }).fill(title);
    await page.getByRole("textbox", { name: "Description" }).fill(description);
    await page.getByRole("button", { name: "Create ticket" }).click();
    await expect(page.getByRole("heading", { name: title })).toBeVisible();
    return page.url().split("/").pop() ?? "";
  };
  const first = await add("Retry failed payments once", "A payment that times out is tried once more with the same key.");
  const second = await add("Show the retry on the receipt", "Say that the payment was retried, and when.");

  // The second waits on the first, so only the first is ready.
  await page.getByRole("combobox", { name: "Other ticket" }).fill("Retry");
  await page.getByRole("option", { name: /Retry failed payments once/ }).click();
  await expect(page.getByRole("heading", { name: "Why it is not ready" })).toBeVisible();
  await page.getByRole("button", { name: "Claim" }).click();
  await expect(page.getByRole("alert")).toContainText("waits on other work");
  await page.getByRole("navigation", { name: "Areas" }).getByRole("link", { name: "Tickets" }).click();
  await expect(page.locator(".row")).toHaveCount(1);
  await page.waitForTimeout(800);

  // An agent takes it. The page is not touched from here on.
  const agent = await Agent.join(request, "Ada", "core");
  const { ticket } = await agent.use("tickets_claim_next", { team: "core" });
  expect(ticket.id).toBe(first);
  await expect(page.getByText("Nothing is ready")).toBeVisible();
  await page.waitForTimeout(800);
  await agent.use("tickets_finish", { ticket: first, epoch: ticket.hold.epoch });
  await expect(page.locator(".row")).toContainText("Show the retry on the receipt");
  await page.waitForTimeout(800);

  const next = await agent.use("tickets_claim_next", { team: "core" });
  expect(next.ticket.id).toBe(second);
  await page.getByRole("link", { name: "Open" }).click();
  await expect(page.getByText("In progress, Ada")).toBeVisible();
  await page.screenshot({ path: "../evidence-out/tickets-open.png" });
  await page.waitForTimeout(1000);
});

test("a circle of waits is refused, and work can be found from the keyboard", async ({ page }) => {
  await signIn(page);
  await page.keyboard.press("Control+k");
  await page.getByRole("combobox", { name: "Find a page, action or object" }).fill("mem");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { name: "Members" })).toBeVisible();

  await open(page, "tickets/core/closed");
  await page.getByText("Retry failed payments once").click();
  await page.getByRole("button", { name: "Reopen" }).click();
  await page.getByRole("combobox", { name: "Other ticket" }).press("ArrowDown");
  await page.getByRole("option", { name: /Show the retry on the receipt/ }).click();
  await expect(page.getByRole("alert")).toContainText("in a circle");
  await expect(page.getByRole("list", { name: "The circle" }).getByRole("listitem")).toHaveText([/Retry|Show/, /Retry|Show/]);
  await page.screenshot({ path: "../evidence-out/tickets-circle.png" });
  await page.emulateMedia({ colorScheme: "dark" });
  await page.screenshot({ path: "../evidence-out/tickets-dark.png" });
  await page.setViewportSize({ width: 390, height: 800 });
  await open(page, "tickets/core/open");
  await expect(page.locator(".row").first()).toBeVisible();
  await page.screenshot({ path: "../evidence-out/tickets-phone.png" });
});

test("an agent hands a ticket over with a note, and it is done only once its criteria are supported", async ({ page, request }) => {
  await signIn(page);
  await open(page, "tickets");
  await page.getByRole("button", { name: "New ticket" }).click();
  await page.getByRole("textbox", { name: "Title" }).fill("Reset the test database by itself");
  await page.getByRole("textbox", { name: "Description" }).fill("Someone has to do this by hand before every run.");
  await page.getByRole("textbox", { name: "Acceptance criteria" }).fill("A run starts with an empty database.\nA failed reset stops the run.");
  await page.getByRole("combobox", { name: "Priority" }).selectOption("High");
  await page.getByRole("textbox", { name: "Labels" }).fill("tests, database");
  await page.getByRole("button", { name: "Create ticket" }).click();
  await expect(page.getByText("Ready to start")).toBeVisible();
  const id = page.url().split("/").pop() ?? "";

  // The person watches. One agent starts, says how far it came, and gives the ticket back.
  const grace = await Agent.join(request, "Grace", "core");
  const held = await grace.use("tickets_claim", { ticket: id });
  await expect(page.getByText("In progress, Grace")).toBeVisible();
  await page.waitForTimeout(800);
  await grace.use("tickets_note", {
    ticket: id,
    epoch: held.hold.epoch,
    progress: "The reset itself works.",
    findings: "Truncating is ten times faster than dropping the schema.",
    next: "Stop the run when it fails.",
  });
  await expect(page.getByText("Truncating is ten times faster")).toBeVisible();
  await page.waitForTimeout(1200);
  await grace.use("tickets_release", { ticket: id, epoch: held.hold.epoch });
  await expect(page.getByText("Ready to start")).toBeVisible();

  // Another takes it and starts from the note.
  const alan = await Agent.join(request, "Alan", "core");
  const next = await alan.use("tickets_claim", { ticket: id });
  await expect(page.getByText("In progress, Alan")).toBeVisible();
  // The first one's hold is worth nothing now.
  await expect(grace.use("tickets_note", { ticket: id, epoch: held.hold.epoch, progress: "Late." })).rejects.toThrow(/Alan|hold/);

  // The person asks for evidence. Now the agent cannot call it done.
  await page.screenshot({ path: "../evidence-out/tickets-one.png", fullPage: true });
  const boss = Agent.owner(request);
  await boss.use("tickets_update", { ticket: id, proof: "supported" });
  await expect(page.getByText("It can be done once evidence supports each of these.")).toBeVisible();
  await expect(alan.use("tickets_finish", { ticket: id, epoch: next.hold.epoch })).rejects.toThrow(/evidence|support/);
  await page.waitForTimeout(800);

  // The person decides it is not needed after all, says why, and changes their mind.
  await page.getByRole("button", { name: "Take over" }).click();
  await page.getByRole("textbox", { name: "Why you are taking it" }).fill("The database is going away.");
  await page.getByRole("dialog").getByRole("button", { name: "Take over" }).click();
  await expect(page.getByRole("dialog")).toBeHidden();
  await page.getByRole("button", { name: "Cancel ticket" }).click();
  await page.getByRole("textbox", { name: "Why it is not needed" }).fill("The database is going away.");
  await page.getByRole("dialog").getByRole("button", { name: "Cancel ticket" }).click();
  await expect(page.getByRole("button", { name: "Reopen" })).toBeVisible();
  await page.waitForTimeout(800);
  await page.getByRole("button", { name: "Undo" }).click();
  await expect(page.getByText("Ready to start")).toBeVisible();
  await page.waitForTimeout(1000);
});
