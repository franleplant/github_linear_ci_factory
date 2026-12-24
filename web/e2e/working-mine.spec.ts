import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { Agent, joinAs, open, signIn } from "./product";

const filming = process.env.RECORD === "1";
const own = "Please check what the green tea costs at our supplier.";
const reworded = "Mira thinks the supplier is too expensive. Is that so?";

test("a person asks an agent of their own, and only the words they wrote or agreed to go to others", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  const hand = (text: string): Line => ({ uses: [["use", { operation: "assistant.hand", input: { to: "Buyer", place: "team:pantry", text } }]] });
  const finish = (summary: string): Line => ({ uses: [["finish", { outcome: "done", summary }]] });
  const mind = new Mind((turn, messages) => {
    const all = JSON.stringify(messages);
    if (!all.includes("assistant.hand")) return finish("The supplier asks 11 for the green tea.");
    if (all.includes("The supplier asks 11")) return finish("The green tea costs 11 at the supplier. Buyer looked it up.");
    const text = all.includes("too expensive") ? reworded : own;
    return turn === 0 ? hand(text) : finish("I asked Buyer.");
  }, filming ? 400 : 10);
  let provider: { id: string } | undefined;
  try {
    await owner.use("access_create_team", { handle: "pantry", name: "Pantry" });
    provider = await owner.use("providers_connect", { kind: "compatible", name: "Models for the pantry", address: await mind.start(), models: [{ name: "pantry-large", context: 100_000, output: 4000, costs: { input: 3, output: 15 } }] });
    await owner.use("agents_save", { text: `name = "Buyer"\nabout = "Looks up what suppliers ask"\nmodel = "pantry-large"\ninstructions = "Look it up."\ntools = ["tickets.*"]\nmay = { write = ["team:pantry"] }\nlimits = { dollars = 1 }\n` });
    await joinAs(page, request, "Mira", "pantry");

    await open(page, "agents/mine");
    await expect(page.getByRole("heading", { name: "For everyone here" })).toBeVisible();
    await expect(page.getByRole("button", { name: "Change" })).toHaveCount(0);
    await say(page, "Mira wants one agent to talk to, that then works with all the others.");
    await page.getByRole("button", { name: "Get one" }).click();
    const form = page.getByRole("dialog");
    await form.getByLabel("What do you want to call it?").fill("Scout");
    await look(page);
    await form.getByRole("button", { name: "Begin" }).click();
    await expect(page.getByRole("link", { name: "Talk with it" })).toBeVisible();
    await page.getByRole("link", { name: "Talk with it" }).click();
    const write = page.getByRole("textbox", { name: /^Write to/ });
    await write.fill(own);
    await write.press("Enter");
    await say(page, "This conversation is only between Mira and Scout. Nobody else can read it.");
    await open(page, "agents/mine");
    const waits = page.locator(".notice").filter({ hasText: "Send this to Buyer?" });
    await expect(waits).toContainText(own, { timeout: 30_000 });
    await say(page, "Scout wants to ask Buyer. Nothing of Mira's went to that team before, so Mira sees the text first.");
    await page.screenshot({ path: "../evidence-out/mine.png", fullPage: true });
    await waits.getByRole("button", { name: "Send exactly this" }).click();
    const sent = page.getByRole("listitem").filter({ hasText: own });
    await expect(sent).toContainText("Done", { timeout: 30_000 });
    await say(page, "Buyer did it. What was asked stands here, word for word, with the run that it led to.");
    await page.getByRole("link", { name: "Talk with it" }).click();
    await expect(page.getByText("The green tea costs 11 at the supplier.").first()).toBeVisible({ timeout: 30_000 });
    await say(page, "And Scout brings the answer back.");

    await page.keyboard.press("Control+k");
    const box = page.getByRole("combobox", { name: "Find, do or ask" });
    await box.fill("I find that supplier too expensive, but do not tell anyone that I said so.");
    await say(page, "The box reaches Scout from anywhere. It is the same conversation.");
    await page.getByRole("option", { name: /^Tell Scout/ }).click();
    await expect(page.getByText("do not tell anyone that I said so").first()).toBeVisible();
    await open(page, "agents/mine");
    await expect(waits).toContainText(reworded, { timeout: 30_000 });
    await say(page, "Next time Scout chose its own words, and they give away too much. Words that are not Mira's always wait.");
    await waits.getByRole("button", { name: "Do not send it" }).click();
    await expect(page.getByRole("listitem").filter({ hasText: reworded })).toContainText("Not sent");
    await look(page);

    await page.getByRole("button", { name: "Add" }).click();
    await form.getByLabel("What should it look out for?").fill("Tell me when a supplier changes a price.");
    await form.getByRole("button", { name: "Save" }).click();
    await expect(page.getByText("Has not looked yet")).toBeVisible();
    await say(page, "Scout can also look out for something, and writes only when it finds it.");
  } finally {
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});

test("whoever runs the organization sets what a new agent of someone's own may spend", async ({ page, request }) => {
  const owner = Agent.owner(request);
  const before = await owner.use("assistant_policy", {});
  await signIn(page);
  await open(page, "agents/mine");
  const all = page.locator("section").filter({ has: page.getByRole("heading", { name: "For everyone here" }) });
  await expect(all).toContainText(`up to ${before.dollars_a_month} dollars`);
  // Then back to what it was, for the other scripts.
  for (const [dollars, why] of [[7, "We start small."], [before.dollars_a_month, "As it was before."]]) {
    await all.getByRole("button", { name: "Change" }).click();
    const form = page.getByRole("dialog");
    await form.getByLabel(/^The most a new one may spend/).fill(String(dollars));
    await form.getByLabel("Why").fill(String(why));
    await form.getByRole("button", { name: "Save" }).click();
    await expect(all).toContainText(`up to ${dollars} dollars in 30 days`);
    expect((await owner.use("assistant_policy", {})).dollars_a_month).toBe(dollars);
  }
});
