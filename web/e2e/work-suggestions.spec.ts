import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { Agent, open, signIn } from "./product";

const filming = process.env.RECORD === "1";

/** A stand-in for a model. It looks for the ticket, reads how tickets are cancelled, and suggests that. */
const suggest = (given: string): Line => {
  if (given.includes("juggle")) return { uses: [["none", { why: "no_operation" }]] };
  const ticket = /about="ticket:(\w+)[^>]*>\nThe lighthouse blinks twice/.exec(given)?.[1];
  if (!ticket) return { uses: [["search", { searches: ["lighthouse"] }]] };
  if (!given.includes("It takes:")) return { uses: [["describe", { operations: ["tickets.cancel"] }]] };
  return { uses: [["suggest", { operation: "tickets.cancel", input: { ticket, reason: "The lens was cleaned." } }]] };
};

test("someone says what they want done, sees the exact action, and only then is it done", { tag: "@film" }, async ({ page, request }) => {
  const mind = new Mind((_, messages) => suggest(messages.map((m) => m.content).join("\n")), filming ? 1500 : 100);
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Coast", handle: "coast", visibility: "organization" }).catch(() => undefined);
  const models = [{ name: "helper-large", context: 400_000, output: 16_000, costs: { input: 1, output: 5 } }];
  const connected = await boss.use("providers_connect", { kind: "compatible", name: "Helping hand", address: await mind.start(), key: "a-key-that-is-sealed", uses: ["agents", "answers", "suggestions"], models });
  try {
    const made = await boss.use("tickets_create", { team: "coast", title: "The lighthouse blinks twice", description: "It should blink once." });
    await signIn(page);
    await say(page, "Sam knows what should happen, and says it in plain words, in the box that is on every screen.");
    await page.getByRole("button", { name: /^Find/ }).filter({ visible: true }).click();
    const box = page.getByRole("combobox", { name: "Find, do or ask" });
    // Enter asks what ends as a question, and otherwise looks for the action.
    await box.fill("Can the lighthouse ticket go?");
    await expect(page.getByRole("option", { name: /^Ask/ })).toHaveAttribute("aria-selected", "true");
    await box.fill("Drop the lighthouse ticket, the lens was cleaned");
    await expect(page.getByRole("option", { name: /^Do/ })).toHaveAttribute("aria-selected", "true");
    await look(page);
    await page.screenshot({ path: "../evidence-out/tell-box.png" });
    await box.press("Enter");
    const action = page.locator(".search-suggested");
    await expect(action.getByRole("heading", { name: "Cancel ticket" })).toBeVisible();
    await say(page, "A model found the action. Sam sees exactly what would be done, and to what.");
    await expect(action).toContainText("The lens was cleaned.");
    await expect(action.getByRole("link", { name: /The lighthouse blinks twice/ }).first()).toBeVisible();
    await expect(action).toContainText("Nothing has changed yet.");
    const state = async () => (await boss.use("tickets_get", { ticket: made.id })).ticket.category as string;
    expect(await state()).toBe("not_started");
    await look(page);
    await page.screenshot({ path: "../evidence-out/suggestion.png" });
    await say(page, "Nothing has happened yet. It happens when Sam agrees.");
    await action.getByRole("button", { name: "Cancel ticket" }).click();
    await expect(page.getByText("Cancel ticket: done")).toBeVisible();
    expect(await state()).toBe("cancelled");
    await page.getByRole("link", { name: /The lighthouse blinks twice/ }).first().click();
    await expect(page.getByText("The lens was cleaned.").first()).toBeVisible();
    await say(page, "It is cancelled, and the history says that a model suggested it.");
    await open(page, "activity");
    await expect(page.getByText("as a model suggested").first()).toBeVisible();

    await open(page, "search");
    await page.getByRole("textbox", { name: "Search everything" }).fill("Please juggle for me");
    await page.getByRole("button", { name: "Suggest an action" }).click();
    await expect(page.getByText("Nothing in Plumbline does this.")).toBeVisible();
    await look(page);
    await say(page, "When there is no such action, it says so.");
  } finally {
    await boss.use("providers_disconnect", { provider: connected.id });
    mind.stop();
  }
});
