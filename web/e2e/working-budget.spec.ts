import { expect, look, say, test } from "./film";
import { Mind } from "./mind";
import { Agent, open, signIn } from "./product";

const filming = process.env.RECORD === "1";

test("an agent's work waits when its budget is used up, its page says until when, and it goes on once a person allows more", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  // One answer of this model can cost up to 6 cents, so it does not fit in 3.
  const text = `name = "Counter"\nabout = "Counts the stock"\nmodel = "stock-large"\ninstructions = "Count the stock."\ntools = ["tickets.*"]\nmay = { write = ["team:stockroom"] }\nlimits = { dollars = 1, dollars_a_month = 0.03 }\n`;
  const mind = new Mind(() => ({ uses: [["finish", { outcome: "done", summary: "There are 48 cups left." }]] }), filming ? 400 : 10);
  let provider: { id: string } | undefined;
  try {
    await owner.use("access_create_team", { handle: "stockroom", name: "Stockroom" });
    provider = await owner.use("providers_connect", { kind: "compatible", name: "Models for the stockroom", address: await mind.start(), models: [{ name: "stock-large", context: 100_000, output: 4000, costs: { input: 3, output: 15 } }] });
    const { agent } = await owner.use("agents_save", { text });
    await owner.use("agents_assign", { agent: agent.id, task: "How many cups are left?", place: "team:stockroom" });
    const states = async () => (await owner.use("runs_list", { place: "team:stockroom" })).items.map((r: { state: string }) => r.state);
    await expect.poll(states, { timeout: 60_000 }).toEqual(["paused"]);

    await signIn(page);
    await open(page, `agents/a/${agent.id}`);
    await expect(page.getByText("Paused, its budget is used up")).toBeVisible();
    await expect(page.getByText("goes on when the budget starts again")).toBeVisible();
    await say(page, "This agent may cost very little in 30 days, and its next step does not fit. So its work waits.");
    await page.screenshot({ path: "../evidence-out/agent-budget-used-up.png", fullPage: true });
    await page.getByRole("link", { name: "Raise what it may cost" }).click();
    await page.getByLabel("30 days, in dollars").fill("5");
    await say(page, "It would go on by itself once the budget starts again. Sam does not want to wait, and allows more.");
    await page.getByRole("button", { name: "Save", exact: true }).click();
    await expect.poll(states, { timeout: 60_000 }).toEqual(["succeeded"]);
    await open(page, `agents/a/${agent.id}`);
    await expect(page.getByText("Its budget is used up")).toHaveCount(0);
    await say(page, "The task that waited went on where it stood, and is done.");
    await look(page);
  } finally {
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});
