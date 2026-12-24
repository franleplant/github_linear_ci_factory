import { expect, look, say, test } from "./film";
import { Mind } from "./mind";
import { Agent, open, signIn } from "./product";

const filming = process.env.RECORD === "1";
const lasting = "Always round prices to whole cents.";

test("a person corrects an agent once, chooses where that is kept, and the next task is given it", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  const text = `name = "Till"\nabout = "Works out prices"\nmodel = "till-large"\ninstructions = "Work out the price."\ntools = ["tickets.*"]\nmay = { write = ["team:tally"] }\nlimits = { dollars = 1 }\n`;
  const mind = new Mind((_, messages) => {
    const told = JSON.stringify(messages).includes(lasting);
    return { uses: [["finish", { outcome: "done", summary: told ? "Three of them cost 12.35." : "Three of them cost 12.345." }]] };
  }, filming ? 400 : 10);
  let provider: { id: string } | undefined;
  try {
    await owner.use("access_create_team", { handle: "tally", name: "Tally" });
    provider = await owner.use("providers_connect", { kind: "compatible", name: "Models for the till", address: await mind.start(), models: [{ name: "till-large", context: 100_000, output: 4000, costs: { input: 3, output: 15 } }] });
    const { agent } = await owner.use("agents_save", { text });
    /** Gives it a task and waits until it is done. */
    const ask = async (task: string) => {
      await owner.use("agents_assign", { agent: agent.id, task, place: "team:tally" });
      await expect.poll(async () => (await owner.use("runs_list", { place: "team:tally", open: true })).items.length, { timeout: 60_000 }).toBe(0);
      return (await owner.use("runs_list", { place: "team:tally" })).items[0].id as string;
    };
    const first = await ask("What do three of them cost?");

    await signIn(page);
    await open(page, `workflows/run/${first}`);
    await expect(page.getByText("Three of them cost 12.345.").first()).toBeVisible();
    await say(page, "The agent gave a price with half a cent in it. Sam does not want to say so every time.");
    await page.getByRole("button", { name: "Correct for good" }).first().click();
    const form = page.getByRole("dialog");
    await form.getByLabel("What should the agent do from now on?").fill(lasting);
    await look(page);
    await form.getByRole("button", { name: "Choose where to keep it" }).click();
    await expect(page.getByRole("heading", { name: "Where should it be kept?" })).toBeVisible();
    await say(page, "Plumbline shows where this can be kept, and whom it would reach there. Nothing has changed yet.");
    await page.screenshot({ path: "../evidence-out/correction.png", fullPage: true });
    await page.getByRole("radio", { name: /The instructions of the agent/ }).check();
    await page.getByRole("button", { name: "Keep exactly this" }).click();
    await expect(page.getByText("Holds", { exact: true })).toBeVisible();
    await say(page, "Sam agreed to exactly this sentence. From now on the agent reads it before every task.");

    const second = await ask("And what do three of the others cost?");
    await page.reload();
    await expect(page.getByText("1 run began with it.")).toBeVisible();
    await say(page, "The next task began with it.");
    await open(page, `workflows/run/${second}`);
    await expect(page.getByText("Three of them cost 12.35.").first()).toBeVisible();
    await page.getByText("Was given 1 correction").click();
    await expect(page.getByRole("link", { name: lasting })).toBeVisible();
    await say(page, "This time the price is right, and the run says which correction it was given.");
    await look(page);
  } finally {
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});
