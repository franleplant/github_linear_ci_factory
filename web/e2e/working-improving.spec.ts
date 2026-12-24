import { expect, look, say, test } from "./film";
import { Mind } from "./mind";
import { Agent, open, signIn } from "./product";

const filming = process.env.RECORD === "1";
const wishes = ["Refund for order 81", "Wrong size sent", "Parcel is late", "Gift card is empty", "Invoice is missing", "Address was changed", "Coupon does not work", "Order came twice", "Box was damaged", "Wants to cancel"];

test("a model proposes a change to an agent from what went wrong, and a person puts it in force after trying it", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  const text = (how: string) => `name = "Returner"\nabout = "Answers wishes about orders"\nmodel = "returns-large"\ninstructions = "${how}"\ntools = ["tickets.*"]\nmay = { write = ["team:returns"] }\nlimits = { dollars = 1 }\n`;
  const better = "Answer each wish. Look up the order first.";
  const mind = new Mind(
    (_, messages) => {
      const all = JSON.stringify(messages);
      if (all.includes("Nobody said which order")) return { uses: [["propose", { text: text(better), about: "In every task that went wrong, it answered without knowing the order. Now it looks that up first." }]] };
      if (all.includes("Look up the order first")) return { uses: [["finish", { outcome: "done", summary: "I looked up the order and answered." }]] };
      return { uses: [["finish", { outcome: "partly", summary: "Nobody said which order it is.", not_done: ["The answer"] }]] };
    },
    filming ? 400 : 10,
  );
  let provider: { id: string } | undefined;
  try {
    await owner.use("access_create_team", { handle: "returns", name: "Returns" });
    provider = await owner.use("providers_connect", { kind: "compatible", name: "Models for returns", address: await mind.start(), uses: ["agents", "drafts"], models: [{ name: "returns-large", context: 100_000, output: 4000, costs: { input: 3, output: 15 } }] });
    const { agent } = await owner.use("agents_save", { text: text("Answer each wish.") });
    for (const w of wishes) await owner.use("agents_assign", { agent: agent.id, task: `Answer this: ${w}`, place: "team:returns" });
    await expect.poll(async () => (await owner.use("runs_list", { place: "team:returns", open: true })).items.length, { timeout: 60_000 }).toBe(0);

    await signIn(page);
    await open(page, `agents/a/${agent.id}`);
    await say(page, "This agent only did half of each of its last ten tasks. Sam asks for a proposal.");
    await page.getByRole("button", { name: "Propose an improvement" }).click();
    await page.getByRole("dialog").getByRole("button", { name: "Propose", exact: true }).click();
    await expect(page.getByRole("heading", { name: "Proposed improvement" })).toBeVisible();
    await expect(page.getByText("it answered without knowing the order")).toBeVisible({ timeout: 30_000 });
    await expect(page.locator(".agent-changed ins")).toContainText(better);
    await expect(page.getByRole("heading", { name: "Learned from 10 tasks that went wrong" })).toBeVisible();
    await expect(page.getByRole("link", { name: "Answer this: Box was damaged" })).toBeVisible();
    await say(page, "A model read what went wrong. It says why, and which line it would change. Nothing has changed yet.");
    await page.screenshot({ path: "../evidence-out/improve.png", fullPage: true });

    await page.getByRole("button", { name: "Try it on past tasks" }).click();
    await page.getByRole("dialog").getByRole("button", { name: "Try it", exact: true }).click();
    const table = page.getByRole("region", { name: "Which is better" });
    await expect(page.getByText("10 tasks count, because both finished them.")).toBeVisible({ timeout: 60_000 });
    await expect(table).toContainText("did better.");
    await say(page, "Both do the same ten tasks again, without keeping anything. The proposal did better.");
    await page.screenshot({ path: "../evidence-out/improve-compared.png", fullPage: true });
    expect((await owner.use("agents_get", { agent: agent.id })).agent.version).toBe(1);

    const apply = page.getByRole("button", { name: "Put it in force" });
    await apply.scrollIntoViewIfNeeded();
    await apply.click();
    await expect.poll(async () => (await owner.use("agents_get", { agent: agent.id })).agent.version).toBe(2);
    await open(page, `agents/a/${agent.id}`);
    await expect(page.getByText(better).first()).toBeVisible();
    await say(page, "Only now does the agent work that way. A person decided it, after seeing what it does.");
    await look(page);
  } finally {
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});
