import { expect, look, say, test } from "./film";
import { Agent, open, signIn } from "./product";

test("an agent breaks a goal into tickets, and nothing is created until a person says so", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Core", handle: "core" }).catch(() => undefined);
  const lin = await Agent.join(request, "Lin", "core");
  await signIn(page);
  await open(page, "tickets/core/proposals");
  await say(page, "Sam has a goal, and no tickets for it yet.");
  await page.getByRole("button", { name: "Break down a goal" }).click();
  await page.getByRole("textbox", { name: "What should be true" }).fill("Customers can pay in euros");
  await page.getByRole("combobox", { name: "Who should propose" }).selectOption("Lin");
  await page.getByRole("button", { name: "Ask for a proposal" }).click();
  await expect(page.getByText("Nobody has proposed anything yet")).toBeVisible();
  const proposal = page.url().split("/").pop() ?? "";

  await say(page, "Lin, an agent, writes a proposal over MCP. It appears by itself.");
  await lin.use("proposals_write", {
    proposal,
    remarks: "Refunds are left out. They need a decision about exchange rates first.",
    changes: [
      { create: { name: "store", title: "Store the currency of each payment", criteria: ["Old payments keep working"] } },
      { create: { name: "form", title: "Let customers choose euros", blocked_by: ["$store"] } },
      { create: { name: "logo", title: "Redraw the logo" } },
    ],
  });
  await expect(page.getByRole("heading", { name: "Store the currency of each payment" })).toBeVisible();
  await expect(page.getByText("After 1")).toBeVisible();
  await look(page);

  await say(page, "The logo has nothing to do with it. Sam takes it out, and adds what was missing.");
  await page.getByRole("button", { name: "Change it" }).click();
  await page.getByRole("button", { name: "Remove Ticket 3" }).click();
  await page.getByRole("button", { name: "Add another ticket" }).click();
  const third = page.getByRole("group", { name: "Ticket 3" });
  await third.getByRole("textbox", { name: "Title" }).fill("Show euros on receipts");
  await third.getByRole("combobox", { name: "Waits on" }).press("ArrowDown");
  await page.getByRole("option", { name: /Ticket 1/ }).click();
  await page.locator("form").getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("heading", { name: "Show euros on receipts" })).toBeVisible();
  await page.screenshot({ path: "../evidence-out/proposal.png", fullPage: true });

  await say(page, "Now all of it is created in one step, with the links.");
  await page.getByRole("button", { name: "Create these tickets" }).click();
  await expect(page.getByRole("heading", { name: "What it became" })).toBeVisible();
  await page.getByRole("link", { name: /Show euros on receipts/ }).click();
  await expect(page.getByRole("heading", { name: "Why it is not ready" })).toBeVisible();
  await expect(page.getByRole("link", { name: /Redraw the logo/ })).toHaveCount(0);
  await say(page, "The receipts wait for the first ticket, just as proposed.");

  // One is left open, so that the checks of every view find one.
  await boss.use("proposals_ask", { team: "core", goal: "Payments never fail without a word", ticket: null });
});

test("a template creates the same linked tickets each time", { tag: "@film" }, async ({ page, request }) => {
  await signIn(page);
  await open(page, "tickets/core/templates");
  await say(page, "Every release needs the same work. Sam writes it down once.");
  await page.getByRole("link", { name: "New template" }).click();
  await page.getByRole("textbox", { name: "Name" }).fill("Release");
  await page.getByRole("textbox", { name: "What differs each time" }).fill("version: The number of the release");
  const step = (n: number) => page.getByRole("group", { name: `Ticket ${n}` });
  await step(1).getByRole("textbox", { name: "Title" }).fill("Test {{version}} by hand");
  await page.getByRole("button", { name: "Add another ticket" }).click();
  await step(2).getByRole("textbox", { name: "Title" }).fill("Publish {{version}}");
  await step(2).getByRole("combobox", { name: "Waits on" }).press("ArrowDown");
  await page.getByRole("option", { name: /Ticket 1/ }).click();
  await page.getByRole("button", { name: "Save template" }).click();
  await expect(page.getByRole("heading", { name: "Release" })).toBeVisible();
  await say(page, "Using it asks only for what differs.");
  await page.getByRole("button", { name: "Create from template" }).click();
  await page.getByRole("textbox", { name: "version" }).fill("2.4");
  await page.getByRole("button", { name: "Create the tickets" }).click();
  await expect(page.getByRole("link", { name: "Test 2.4 by hand" })).toBeVisible();
  await expect(page.getByRole("link", { name: "Publish 2.4" })).toBeVisible();
  await say(page, "Both tickets are there, and publishing waits for the test.");
  await page.screenshot({ path: "../evidence-out/template.png", fullPage: true });
  await Agent.owner(request).use("tickets_ready", { team: "core" });
});

test("what an agent learns reaches the next agent, and people can correct it", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  const lin = await Agent.join(request, "Kim", "core");
  const ticket = await boss.use("tickets_create", { team: "core", title: "Speed up the payment tests", description: "They take nine minutes.", unrelated: true });
  await signIn(page);
  await open(page, "tickets/core/memory");
  await say(page, "Kim, an agent, saves something it learned about the tests.");
  const fact = await lin.use("memory_save", { place: "team:core", text: "The payment tests need the test database to be reset by hand.", source: `ticket:${ticket.id}` });
  await expect(page.getByText("need the test database to be reset by hand")).toBeVisible();
  await look(page);
  await say(page, "Sam knows better, and corrects it. What it said before is kept.");
  await page.getByRole("button", { name: "Correct" }).click();
  await page.getByRole("textbox", { name: "What holds" }).fill("The payment tests reset the test database themselves since May.");
  await page.getByRole("dialog").getByRole("button", { name: "Correct fact" }).click();
  await expect(page.getByRole("list", { name: "Memory" }).getByText("themselves since May")).toBeVisible();
  await expect(page.getByText("Said something else before")).toBeVisible();
  await page.screenshot({ path: "../evidence-out/memory.png", fullPage: true });
  await say(page, "This is what any agent gets when it starts on a ticket about those tests.");
  await open(page, `tickets/t/${ticket.id}`);
  await page.getByRole("link", { name: "What an agent starts with" }).click();
  await expect(page.getByText("themselves since May")).toBeVisible();
  await page.getByText("themselves since May").scrollIntoViewIfNeeded();
  await page.screenshot({ path: "../evidence-out/starting-context.png", fullPage: true });
  await say(page, "The corrected fact is in it, with everything else that matters for the work.");
  const given = await lin.use("tickets_context", { ticket: ticket.id });
  expect(JSON.stringify(given.sections)).toContain("themselves since May");
  await boss.use("memory_save", { place: "team:core", text: "Payments were sent by fax." }).then((old) => boss.use("memory_retire", { fact: old.id, reason: "There is no fax any more." }));
  expect(fact.id).toBeTruthy();
});

test("an edit made offline that no longer fits is decided on, and old tickets are short", async ({ page, request }) => {
  const boss = Agent.owner(request);
  const ticket = await boss.use("tickets_create", { team: "core", title: "Write on a train", description: "", unrelated: true });
  const { position } = await boss.use("tickets_pull", { team: "core" });
  await boss.use("tickets_update", { ticket: ticket.id, title: "Write in the office" });
  const sent = await boss.use("tickets_sync", {
    position,
    edits: [{ update: { change: { ticket: ticket.id, title: "Write on a fast train", priority: 1 } } }],
  });
  expect(sent.conflicts).toHaveLength(1);
  await signIn(page);
  await open(page, `tickets/t/${ticket.id}`);
  const edits = page.getByRole("list", { name: "Edits to decide on" });
  await expect(edits).toContainText("Write on a fast train");
  await expect(page.getByRole("button", { name: "High" })).toBeVisible();
  await page.screenshot({ path: "../evidence-out/conflict.png" });
  await edits.getByRole("button", { name: "Take it" }).click();
  await expect(page.getByRole("heading", { name: "Write on a fast train" })).toBeVisible();
  await expect(edits).toBeHidden();

  await boss.use("tickets_cancel", { ticket: ticket.id, reason: "The train was cancelled." });
  await boss.use("tickets_summarize", { ticket: ticket.id, summary: "Nothing was written, because there was no train." });
  await expect(page.getByText("because there was no train")).toBeVisible();
  await page.getByRole("button", { name: "Show the original" }).click();
  await expect(page.getByText("No description.")).toBeVisible();

  // Left behind for the checks of every view.
  const other = await boss.use("tickets_create", { team: "core", title: "Two people edit this", description: "", unrelated: true });
  const at = (await boss.use("tickets_pull", { team: "core" })).position;
  await boss.use("tickets_update", { ticket: other.id, labels: ["office"] });
  await boss.use("tickets_sync", { position: at, edits: [{ update: { change: { ticket: other.id, labels: ["train"] } } }] });
});

test("a list that a key opened stays open on a slow machine, although the page scrolls to it", async ({ page }) => {
  await signIn(page);
  await open(page, "tickets/core/new-template");
  await page.getByRole("button", { name: "Add another ticket" }).click();
  await page.setViewportSize({ width: 1280, height: 500 });
  await (await page.context().newCDPSession(page)).send("Emulation.setCPUThrottlingRate", { rate: 6 });
  const box = page.getByRole("group", { name: "Ticket 2" }).getByRole("combobox", { name: "Waits on" });
  // Without the rule in Picker, about every second round loses the list.
  for (let round = 0; round < 8; round++) {
    await page.evaluate(() => {
      (document.activeElement as HTMLElement | null)?.blur();
      scrollTo(0, 0);
    });
    await box.press("ArrowDown");
    await page.waitForTimeout(400);
    await expect(page.getByRole("option", { name: /Ticket 1/ })).toBeVisible();
    await page.keyboard.press("Escape");
  }
});

test("a type of ticket starts with a text and says what it needs", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Lantern", handle: "lantern" });
  await signIn(page);
  await open(page, "tickets/lantern/workflow");
  await say(page, "This team wants every bug report to say the same things.");
  await page.getByRole("button", { name: "Set up Bug" }).click();
  const setup = page.getByRole("dialog", { name: "Set up Bug" });
  await setup.getByLabel("The description starts with").fill("What happens:\n\nWhat should happen:");
  await setup.getByLabel("Acceptance criteria").first().fill("A test fails without the repair");
  await setup.getByRole("checkbox", { name: "Description" }).check();
  await setup.getByRole("checkbox", { name: "Estimate" }).check();
  await say(page, "New bugs start with this text. The description and an estimate have to be filled in.");
  await setup.getByRole("button", { name: "Save" }).click();
  await expect(page.getByText("Has to be filled in: Description and Estimate")).toBeVisible();
  await page.screenshot({ path: "../evidence-out/type-templates.png", fullPage: true });

  await open(page, "tickets/lantern");
  await page.getByRole("button", { name: "New ticket" }).first().click();
  const form = page.getByRole("dialog", { name: "New ticket" });
  await form.getByLabel("Title").fill("The lamp goes out at noon");
  await form.getByLabel("Type").selectOption("bug");
  await expect(form.getByLabel("Description")).toHaveValue("What happens:\n\nWhat should happen:");
  await expect(form.getByLabel("Acceptance criteria")).toHaveValue("A test fails without the repair");
  await say(page, "Choosing Bug brings the text of the team.");
  await expect(form.getByLabel("Estimate")).toHaveAttribute("required");
  await form.getByLabel("Estimate").fill("2");
  await form.getByRole("button", { name: "Create ticket" }).click();
  await expect(form.getByText(/needs a description\. Fill that in first/)).toBeVisible();
  await page.screenshot({ path: "../evidence-out/type-refused.png" });
  await say(page, "The text of the team alone does not count as a description, so what is missing is named.");
  await form.getByLabel("Description").fill("What happens: it goes out at noon.\n\nWhat should happen: it stays on.");
  await form.getByRole("button", { name: "Create ticket" }).click();
  await expect(page.getByRole("heading", { name: "The lamp goes out at noon", level: 1 })).toBeVisible();
  await expect(page.getByText("A test fails without the repair")).toBeVisible();
});
