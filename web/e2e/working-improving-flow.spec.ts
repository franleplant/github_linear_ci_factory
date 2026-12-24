import { expect, look, say, test } from "./film";
import { Mind } from "./mind";
import { Agent, open, signIn } from "./product";

const filming = process.env.RECORD === "1";
const wishes = ["Lamp is broken", "Cup has a crack", "Clock is slow", "Radio is silent", "Chair wobbles", "Kettle leaks", "Mirror is bent", "Door squeaks", "Fan is loud", "Shelf fell down"];

test("a model proposes a change to a workflow from its runs, and a person puts it in force after trying it", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  const text = (task: string) => `name = "Repair wishes"\non = [{ by_hand = true }]\ninputs = [{ name = "wish" }]\n\n[limits]\ndollars = 1\n\n[[steps]]\nid = "answer"\n\n[steps.agent]\nagent = "Restorer"\ntask = "${task}: {{ inputs.wish }}"\n`;
  const better = "Find the guarantee, then answer this";
  const mind = new Mind(
    (_, messages) => {
      const all = JSON.stringify(messages);
      if (all.includes("Nobody said whether it has a guarantee")) return { uses: [["propose", { text: text(better), about: "Every run that went wrong did not know about the guarantee. The task asks for that first now." }]] };
      if (all.includes("Find the guarantee")) return { uses: [["finish", { outcome: "done", summary: "I found the guarantee and answered." }]] };
      return { uses: [["finish", { outcome: "partly", summary: "Nobody said whether it has a guarantee.", not_done: ["The answer"] }]] };
    },
    filming ? 400 : 10,
  );
  let provider: { id: string } | undefined;
  try {
    await owner.use("access_create_team", { handle: "repairs", name: "Repairs" });
    provider = await owner.use("providers_connect", { kind: "compatible", name: "Models for repairs", address: await mind.start(), uses: ["agents", "drafts"], models: [{ name: "repairs-large", context: 100_000, output: 4000, costs: { input: 3, output: 15 } }] });
    await owner.use("agents_save", { text: `name = "Restorer"\nabout = "Answers wishes about repairs"\nmodel = "repairs-large"\ninstructions = "Answer each wish."\nlimits = { dollars = 1 }\n` });
    const flow = await owner.use("workflows_save", { place: "team:repairs", text: text("Answer this") });
    await owner.use("workflows_turn_on", { workflow: flow.id });
    for (const wish of wishes) await owner.use("workflows_start", { workflow: flow.id, inputs: { wish } });
    await expect.poll(async () => (await owner.use("runs_list", { place: "team:repairs", open: true })).items.length, { timeout: 60_000 }).toBe(0);

    await signIn(page);
    await open(page, `workflows/w/${flow.id}`);
    await say(page, "This workflow ran ten times, and each time only half of the work was done. Sam looks at what came of it.");
    await page.getByRole("link", { name: "What came of it" }).click();
    await page.getByRole("button", { name: "Propose an improvement" }).click();
    await page.getByRole("dialog").getByRole("button", { name: "Propose", exact: true }).click();
    await expect(page.getByText("did not know about the guarantee")).toBeVisible({ timeout: 30_000 });
    await expect(page.locator(".agent-changed ins")).toContainText(better);
    await say(page, "A model read what went wrong, and would change what the workflow asks for. Nothing has changed yet.");
    await page.screenshot({ path: "../evidence-out/improve-flow.png", fullPage: true });

    await page.getByRole("button", { name: "Try it on past runs" }).click();
    await page.getByRole("dialog").getByRole("button", { name: "Try it", exact: true }).click();
    const table = page.getByRole("region", { name: "Which is better" });
    await expect(page.getByText("10 tasks count, because both finished them.")).toBeVisible({ timeout: 60_000 });
    await expect(table).toContainText("did better.");
    await say(page, "Both versions do the same ten runs again. Agents only rehearse, so nothing is kept. The proposal did better.");
    await page.screenshot({ path: "../evidence-out/improve-flow-compared.png", fullPage: true });

    const version = async () => (await owner.use("workflows_get", { workflow: flow.id })).workflow.version;
    expect(await version()).toBe(1);
    const apply = page.getByRole("button", { name: "Put it in force" });
    await apply.scrollIntoViewIfNeeded();
    await apply.click();
    await expect.poll(version).toBe(2);
    await open(page, `workflows/w/${flow.id}/text`);
    await expect(page.getByText("Find the guarantee").first()).toBeVisible();
    await say(page, "Now the workflow asks for it. A person decided that, after seeing what it does.");
    await look(page);
  } finally {
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});
