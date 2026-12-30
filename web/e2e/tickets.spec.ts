import { expect, look, say, test } from "./film";
import { Agent, open, signIn } from "./product";

test("a person plans work, and an agent claims and finishes it over MCP while they watch", { tag: "@film" }, async ({ page, request }) => {
  await signIn(page);
  await say(page, "Sam has just signed in. First, a team.");
  await open(page, "members/teams");
  await page.getByRole("button", { name: "New team" }).click();
  await page.getByRole("textbox", { name: "Name", exact: true }).fill("Core");
  await page.getByRole("textbox", { name: "Name in addresses" }).fill("core");
  await page.getByRole("button", { name: "Create team" }).click();
  await expect(page.getByRole("heading", { name: "Core" })).toBeVisible();
  await open(page, "tickets/core/open");
  await expect(page.getByText("There is no open work")).toBeVisible();

  const add = async (title: string, description: string) => {
    await open(page, "tickets/core/open");
    await page.getByRole("button", { name: "New ticket" }).click();
    await page.getByRole("textbox", { name: "Title" }).fill(title);
    await page.getByRole("textbox", { name: "Description" }).fill(description);
    await page.getByRole("button", { name: "Create ticket" }).click();
    await expect(page.getByRole("heading", { name: title })).toBeVisible();
    return page.url().split("/").pop() ?? "";
  };
  await say(page, "Sam writes down two pieces of work.");
  const first = await add("Retry failed payments once", "A payment that times out is tried once more with the same key.");
  const second = await add("Show the retry on the receipt", "Say that the payment was retried, and when.");

  await say(page, "The receipt can only change once retries exist, so this ticket has to wait.");
  // The second waits on the first, so only the first is ready.
  await page.getByRole("button", { name: "Add a link" }).click();
  await page.getByRole("combobox", { name: "Other ticket" }).fill("Retry");
  await page.getByRole("option", { name: /Retry failed payments once/ }).click();
  await expect(page.getByRole("heading", { name: "Why it is not ready" })).toBeVisible();
  await say(page, "Sam tries to start it anyway.");
  await page.getByRole("button", { name: "Take ticket" }).click();
  await expect(page.getByRole("alert")).toContainText("waits on other work");
  await say(page, "Refused, with the reason. The Ready list shows only what can start now.");
  await open(page, "tickets/core/open");
  await expect(page.locator(".row")).toHaveCount(2);
  await page.getByRole("navigation", { name: "Which tickets" }).getByRole("link", { name: "Ready" }).click();
  await expect(page.locator(".row")).toHaveCount(1);
  await look(page);

  // An agent takes it. The page is not touched from here on.
  const agent = await Agent.join(request, "Ada", "core");
  await say(page, "Ada, an agent, now asks for work over MCP. Sam does not touch the page.");
  const { ticket } = await agent.use("tickets_claim_next", { team: "core" });
  expect(ticket.id).toBe(first);
  await expect(page.getByText("Nothing is ready")).toBeVisible();
  await look(page);
  await say(page, "Ada claimed the first ticket, so nothing is ready. Next, Ada finishes it.");
  await agent.use("tickets_finish", { ticket: first, epoch: ticket.hold.epoch });
  await expect(page.locator(".row")).toContainText("Show the retry on the receipt");
  await look(page);

  await say(page, "With the first one done, the second became ready by itself. Ada takes that too.");
  const next = await agent.use("tickets_claim_next", { team: "core" });
  expect(next.ticket.id).toBe(second);
  await look(page);
  await say(page, "Under Open, Sam can see who is working on what.");
  await page.getByRole("link", { name: "Open" }).click();
  await expect(page.locator(".grouped").filter({ has: page.getByRole("heading", { name: "In progress" }) }).locator(".row")).toContainText("Ada");
  await page.screenshot({ path: "../evidence-out/tickets-open.png" });
  await say(page, "One person and one agent, on the same tickets, with the same rules.");
});

test("a circle of waits is refused, and work can be found from the keyboard", async ({ page }) => {
  await signIn(page);
  await page.keyboard.press("Control+k");
  await page.getByRole("combobox", { name: "Find, do or ask" }).fill("members");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { name: "Members" })).toBeVisible();

  await open(page, "tickets/core/closed");
  await page.getByText("Retry failed payments once").click();
  await page.getByRole("button", { name: "Reopen" }).click();
  await page.locator("form").getByRole("button", { name: "Reopen" }).click();
  await page.getByRole("button", { name: "Add a link" }).click();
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

test("an agent hands a ticket over with a note, and it is done only once its criteria are supported", { tag: "@film" }, async ({ page, request }) => {
  await signIn(page);
  await open(page, "tickets/core");
  await say(page, "A ticket can say what must be true before it is done.");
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
  await say(page, "Grace, an agent, claims it over MCP. Sam only watches.");
  const held = await grace.use("tickets_claim", { ticket: id });
  await expect(page.getByText("In progress, Grace")).toBeVisible();
  await say(page, "Grace writes down how far the work came, for whoever comes next.");
  await grace.use("tickets_note", {
    ticket: id,
    epoch: held.hold.epoch,
    progress: "The reset itself works.",
    findings: "Truncating is ten times faster than dropping the schema.",
    next: "Stop the run when it fails.",
  });
  await expect(page.getByText("Truncating is ten times faster")).toBeVisible();
  await look(page);
  await say(page, "Then Grace gives the ticket back, unfinished. It is ready again.");
  await grace.use("tickets_release", { ticket: id, epoch: held.hold.epoch });
  await expect(page.getByText("Ready to start")).toBeVisible();

  // Another takes it and starts from the note.
  const alan = await Agent.join(request, "Alan", "core");
  await say(page, "Alan, another agent, takes it and starts from that note.");
  const next = await alan.use("tickets_claim", { ticket: id });
  await expect(page.getByText("In progress, Alan")).toBeVisible();
  // The first one's hold is worth nothing now.
  await expect(grace.use("tickets_note", { ticket: id, epoch: held.hold.epoch, progress: "Late." })).rejects.toThrow(/Alan|hold/);

  // The person asks for evidence. Now the agent cannot call it done.
  await page.screenshot({ path: "../evidence-out/tickets-one.png", fullPage: true });
  const boss = Agent.owner(request);
  await say(page, "Now this ticket is set to need evidence for each criterion.");
  await boss.use("tickets_update", { ticket: id, proof: "supported" });
  await expect(page.getByText("It can be done once evidence supports each of these.")).toBeVisible();
  await expect(alan.use("tickets_finish", { ticket: id, epoch: next.hold.epoch })).rejects.toThrow(/evidence|support/);
  await say(page, "Alan tries to finish without evidence, and is refused.");

  // The person decides it is not needed after all, says why, and changes their mind.
  await say(page, "Sam can take the ticket from an agent, and has to say why.");
  await page.getByRole("button", { name: "Take over" }).click();
  await page.getByRole("textbox", { name: "Why you are taking it" }).fill("The database is going away.");
  await page.getByRole("dialog").getByRole("button", { name: "Take over" }).click();
  await expect(page.getByRole("dialog")).toBeHidden();
  await say(page, "Sam decides it is not needed at all.");
  await page.getByRole("button", { name: "Cancel ticket" }).click();
  await page.getByRole("textbox", { name: "Why it is not needed" }).fill("The database is going away.");
  await page.getByRole("dialog").getByRole("button", { name: "Cancel ticket" }).click();
  await expect(page.getByRole("button", { name: "Reopen" })).toBeVisible();
  await say(page, "Then Sam changes their mind. Nothing was lost.");
  await page.getByRole("button", { name: "Undo" }).click();
  await expect(page.getByText("Ready to start")).toBeVisible();
});
