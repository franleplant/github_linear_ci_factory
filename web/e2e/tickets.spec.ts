import { expect, look, say, test } from "./film";
import { Agent, open, signIn } from "./product";

test("a person plans work, and an agent claims and finishes it over MCP while they watch", { tag: "@film" }, async ({ page, request }) => {
  await signIn(page);
  await say(page, "Sam has just signed in to a new organization. First, a team.");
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
  await say(page, "Sam writes down two pieces of work.");
  const first = await add("Retry failed payments once", "A payment that times out is tried once more with the same key.");
  const second = await add("Show the retry on the receipt", "Say that the payment was retried, and when.");

  await say(page, "The receipt can only change once retries exist, so this ticket has to wait.");
  // The second waits on the first, so only the first is ready.
  await page.getByRole("combobox", { name: "Wait on another ticket" }).fill("Retry");
  await page.getByRole("option", { name: /Retry failed payments once/ }).click();
  await expect(page.getByRole("heading", { name: "Waits on" })).toBeVisible();
  await say(page, "Sam tries to start it anyway.");
  await page.getByRole("button", { name: "Claim" }).click();
  await expect(page.getByRole("alert")).toContainText("waits on other work");
  await say(page, "Refused, with the reason. The Ready list shows only what can start now.");
  await page.getByRole("navigation", { name: "Areas" }).getByRole("link", { name: "Tickets" }).click();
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
  await expect(page.getByText("In progress, Ada")).toBeVisible();
  await page.screenshot({ path: "../evidence-out/tickets-open.png" });
  await say(page, "One person and one agent, on the same tickets, with the same rules.");
});

test("a circle of waits is refused, and work can be found from the keyboard", async ({ page }) => {
  await signIn(page);
  await page.keyboard.press("Control+k");
  await page.getByRole("combobox", { name: "Find a page, action or object" }).fill("mem");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { name: "Members" })).toBeVisible();

  await open(page, "tickets/finished");
  await page.getByText("Retry failed payments once").click();
  await page.getByRole("button", { name: "Reopen" }).click();
  await page.getByRole("combobox", { name: "Wait on another ticket" }).press("ArrowDown");
  await page.getByRole("option", { name: /Show the retry on the receipt/ }).click();
  await expect(page.getByRole("alert")).toContainText("in a circle");
  await page.screenshot({ path: "../evidence-out/tickets-circle.png" });
  await page.emulateMedia({ colorScheme: "dark" });
  await page.screenshot({ path: "../evidence-out/tickets-dark.png" });
  await page.setViewportSize({ width: 390, height: 800 });
  await open(page, "tickets/open");
  await expect(page.locator(".row").first()).toBeVisible();
  await page.screenshot({ path: "../evidence-out/tickets-phone.png" });
});
