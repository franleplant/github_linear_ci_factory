import { expect, look, say, test } from "./film";
import { Mind } from "./mind";
import { Agent, open, signIn } from "./product";

const filming = process.env.RECORD === "1";
const question = "Why do we close early on Sundays?";

test("someone decides what a model provider gets, and sees what each part sends", { tag: "@film" }, async ({ page, request }) => {
  // It says that it does not know, which is an answer too. What counts here is whether it was asked.
  let asked = 0;
  const mind = new Mind(
    (_, messages) => {
      if (JSON.stringify(messages).includes(question)) asked++;
      return { uses: [["answer", { statements: [] }]] };
    },
    filming ? 1500 : 100,
  );
  const address = await mind.start();
  const owner = Agent.owner(request);
  const before = (await owner.use("providers_uses", {})).items as { what: string; on: boolean }[];
  try {
    await signIn(page);
    await open(page, "agents/models");
    await say(page, "Sam connects a model that the company runs itself.");
    await page.getByRole("button", { name: "Connect another model" }).first().click();
    const form = page.getByRole("dialog");
    await form.getByLabel("What to call it").fill("Our own model");
    await form.getByLabel("Address").fill(address);
    await form.getByLabel("Model, as the service calls it").fill("sunday-large");
    // Only with the first provider. The other scripts may have left one.
    const first = (await form.getByRole("group", { name: "What may use it" }).count()) > 0;
    if (first) {
      await say(page, "Five parts of Plumbline could use it. Each says what it would send.");
      await look(page);
      await form.getByLabel(/^Answers to questions/).uncheck();
    }
    await form.getByRole("button", { name: "Connect" }).click();
    await expect(form).toBeHidden();
    const uses = page.locator(".model-uses");
    const answers = uses.getByRole("listitem").filter({ hasText: "Answers to questions" });
    if (!first) await owner.use("providers_set_use", { use: "answers", on: false });

    await say(page, "Sam wants no questions sent for now, so answers are off. What is off sends nothing.");
    await look(page);
    await expect(answers).toContainText("Sends nothing");
    await expect(owner.use("search_ask", { question })).rejects.toThrow(/turn this on under Agents, Models/);
    expect(asked).toBe(0);

    await say(page, "One press turns them on. From then on the page says who gets what.");
    await answers.getByRole("button", { name: /^Turn on/ }).click();
    await expect(answers).toContainText("Sends to");
    await look(page);
    await owner.use("search_ask", { question });
    await expect.poll(() => asked).toBeGreaterThan(0);

    await say(page, "And one press stops it again, also for a question that is on its way.");
    await answers.getByRole("button", { name: /^Turn off/ }).click();
    await expect(answers).toContainText("Sends nothing");
    const last = asked;
    await expect(owner.use("search_ask", { question })).rejects.toThrow(/turn this on/);
    expect(asked).toBe(last);
  } finally {
    mind.stop();
    for (const u of before) await owner.use("providers_set_use", { use: u.what, on: u.on });
    const { items } = await owner.use("providers_list", {});
    for (const p of items as { id: string; name: string }[]) if (p.name === "Our own model") await owner.use("providers_disconnect", { provider: p.id });
  }
});
