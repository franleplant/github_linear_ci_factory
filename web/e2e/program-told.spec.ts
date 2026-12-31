import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { member } from "./person";
import { Agent, asSam, open } from "./product";
import { Machine } from "./stand-in";

test.use({ full: false });

test("a person tells an agent in a program of its own something while it works, also just before it is done, and it waits while its model is away", { tag: "@film" }, async ({ page, request, browser }) => {
  const owner = Agent.owner(request);
  const mind = new Mind((turn, messages): Line => ({ thought: `Slab ${turn + 1} goes to the ${JSON.stringify(messages).includes("green yard") ? "green" : "blue"} yard.`, uses: [] }), 100);
  let provider: { id: string } | undefined;
  try {
    await owner.use("access_create_team", { handle: "terrazzo-yard", name: "Terrazzo yard" });
    const models = { kind: "compatible", name: "Models for the terrazzo yard", address: await mind.start(), models: [{ name: "terrazzo-large", context: 200_000, output: 4000, costs: { input: 3, output: 15 } }] };
    provider = await owner.use("providers_connect", models);
    const tilda = await member(browser, "Tilda Terrazzo");
    await owner.use("access_give", { place: "team:terrazzo-yard", to: { member: tilda.id }, level: "write" });
    await asSam(request, "agent_programs.set", { name: "terrazzo-coder", image: `registry.example.com/terrazzo/coder@sha256:${"6e".repeat(32)}`, command: "work", speaks: "compatible" });
    const text = `name = "Slab mover"\nmodel = "terrazzo-large"\nprogram = "terrazzo-coder"\nhands = ["read", "change", "run"]\ninstructions = "You move slabs."\ntools = ["tickets.*"]\nmay = { write = ["team:terrazzo-yard"] }\nlimits = { dollars = 5 }`;
    const agent = (await owner.use("agents_save", { text })).agent.id as string;
    await owner.use("access_set_sponsor", { agent, sponsor: { member: tilda.id } });
    const machine = await Machine.attach(request, owner, "terrazzo-bench", "team:terrazzo-yard");
    const ticket = (await owner.use("tickets_create", { team: "terrazzo-yard", title: "Move the slabs", unrelated: true })).id as string;
    await owner.use("tickets_give_out", { to: [{ agent, ticket }] });

    const attempt = await machine.take();
    const errand = await machine.errand(attempt);
    const messages: object[] = [{ role: "user", content: "Move the slabs." }];
    const ask = async () => {
      const number = await machine.think(attempt, messages);
      return () => machine.thought(attempt, number);
    };
    const goesOn = async (said: string) => {
      await expect.poll(await ask(), { timeout: 30_000 }).toEqual(expect.objectContaining({ content: said }));
      messages.push({ role: "assistant", content: said }, { role: "user", content: "Go on." });
    };
    await goesOn("Slab 1 goes to the blue yard.");

    await page.context().addCookies(tilda.cookies);
    await open(page, `workflows/run/${attempt.run}`);
    await page.getByRole("link", { name: "Watch or steer it" }).click();
    const box = page.getByRole("textbox", { name: "Write a comment" });
    await say(page, "This agent works in a program of its own, and moves the slabs to the wrong yard.");
    await box.fill("Move them to the green yard.");
    await page.getByRole("button", { name: "Send", exact: true }).click();
    await expect(page.getByText("Slab mover (agent) has not read your last message yet.")).toBeVisible();
    await look(page);
    await goesOn("Slab 2 goes to the green yard.");
    await expect(page.getByText(/^Slab mover \(agent\) reads this too, unless you name someone\. Read your last message /)).toBeVisible({ timeout: 30_000 });
    await say(page, "It read that with its next question, and the page says so. It goes on in the right yard.");
    await look(page);

    mind.refuses = true;
    const waits = await ask();
    await expect(page.getByText("Waiting for its model")).toBeVisible({ timeout: 30_000 });
    await say(page, "Its model is away. The program does not give up: its question waits, and its machine stays.");
    await look(page);
    await open(page, `workflows/run/${attempt.run}`);
    await expect(page.getByText("Waits, because its model does not answer.")).toBeVisible();
    await look(page);
    await page.getByRole("link", { name: "Watch or steer it" }).click();
    await machine.renew(attempt);
    expect(await waits()).toBeUndefined();
    mind.refuses = false;
    // Whoever puts the key right lets everything go on that waits for it.
    await owner.use("providers_connect", { provider: provider!.id, ...models });
    await expect.poll(waits, { timeout: 90_000 }).toEqual(expect.objectContaining({ content: "Slab 3 goes to the green yard." }));

    await box.fill("Label each slab too.");
    await page.getByRole("button", { name: "Send", exact: true }).click();
    await expect(page.getByText("Slab mover (agent) has not read your last message yet.")).toBeVisible();
    await machine.did(attempt, errand.number, "All slabs are moved.");
    // It was done, and had not read that. So it goes on where it was.
    const again = await machine.errand(attempt);
    expect(JSON.stringify(again.what)).toContain("All slabs are moved.");
    const last = await machine.think(attempt, [{ role: "user", content: "Move the slabs, and what came since." }]);
    await expect.poll(() => machine.thought(attempt, last)).toBeTruthy();
    expect(JSON.stringify(mind.heard.at(-1)!.messages)).toContain("Label each slab too.");
    await expect(page.getByText(/^Slab mover \(agent\) reads this too, unless you name someone\. Read your last message /)).toBeVisible({ timeout: 30_000 });
    await machine.did(attempt, again.number, "All slabs are moved and labelled.");
    await expect.poll(async () => (await owner.use("runs_get", { run: attempt.run })).run.state, { timeout: 30_000 }).toBe("succeeded");
  } finally {
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    await asSam(request, "agent_programs.remove", { name: "terrazzo-coder" }).catch(() => undefined);
    mind.stop();
  }
});
