import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { member } from "./person";
import { Agent, asSam, open } from "./product";
import { Machine } from "./stand-in";

test.use({ full: false });

test("an agent that works in a program of its own keeps its machine at its limit, and goes on there once it gets more", { tag: "@film" }, async ({ page, request, browser }) => {
  const owner = Agent.owner(request);
  const mind = new Mind((turn, messages): Line => {
    const isNear = JSON.stringify(messages.at(-1)).includes("When that is used up");
    return { thought: isNear ? "Three of five floors are laid, and pushed. Two are left, one question each." : `Floor ${turn + 1} is laid.`, uses: [] };
  }, 100);
  let provider: { id: string } | undefined;
  try {
    await owner.use("access_create_team", { handle: "mosaic-yard", name: "Mosaic yard" });
    provider = await owner.use("providers_connect", { kind: "compatible", name: "Models for the mosaic yard", address: await mind.start(), models: [{ name: "mosaic-large", context: 200_000, output: 4000, costs: { input: 3, output: 15 } }] });
    const tessa = await member(browser, "Tessa Mosaicist");
    await owner.use("access_give", { place: "team:mosaic-yard", to: { member: tessa.id }, level: "write" });
    await asSam(request, "agent_programs.set", { name: "mosaic-coder", image: `registry.example.com/mosaic/coder@sha256:${"5e".repeat(32)}`, command: "work", speaks: "compatible" });
    const text = `name = "Floor layer"\nmodel = "mosaic-large"\nprogram = "mosaic-coder"\nhands = ["read", "change", "run"]\ninstructions = "You lay floors."\ntools = ["tickets.*"]\nmay = { write = ["team:mosaic-yard"] }\nlimits = { dollars = 5, requests = 3 }`;
    const agent = (await owner.use("agents_save", { text })).agent.id as string;
    await owner.use("access_set_sponsor", { agent, sponsor: { member: tessa.id } });
    const machine = await Machine.attach(request, owner, "mosaic-bench", "team:mosaic-yard");
    const ticket = (await owner.use("tickets_create", { team: "mosaic-yard", title: "Lay five mosaic floors", unrelated: true })).id as string;
    await owner.use("tickets_give_out", { to: [{ agent, ticket }] });

    const attempt = await machine.take();
    const errand = await machine.errand(attempt);
    const messages: object[] = [{ role: "user", content: "Lay five floors." }];
    const ask = async () => {
      const number = await machine.think(attempt, messages);
      return { number, hears: () => machine.thought(attempt, number) };
    };
    for (let n = 1; n <= 3; n++) {
      const { hears } = await ask();
      await expect.poll(hears).toBeTruthy();
      messages.push({ role: "assistant", content: (await hears())!.content }, { role: "user", content: "Go on." });
    }
    const waits = await ask();
    expect(await waits.hears()).toBeUndefined();

    await page.context().addCookies(tessa.cookies);
    await open(page, "home");
    const line = page.getByRole("link", { name: "Floor layer asked its model as often as it may" });
    await expect(line).toBeVisible({ timeout: 30_000 });
    await line.click();
    await expect(page.getByText("Three of five floors are laid, and pushed.")).toBeVisible();
    await expect(page.getByText(/in the next two hours it goes on where it stopped/)).toBeVisible();
    await say(page, "This agent works in a program of its own. It was told before its last question, so it says how far it is.");
    await look(page);
    await open(page, `workflows/run/${attempt.run}`);
    await expect(page.getByText("Waits, because it asked its model as often as it may")).toBeVisible();
    await say(page, "It did not stop. Its machine stays for two hours, with everything on it.");
    await look(page);
    // The machine still has it, and nothing was answered meanwhile.
    await machine.renew(attempt);
    expect(await waits.hears()).toBeUndefined();
    await page.getByRole("button", { name: "Give 3 more requests" }).click();
    await expect.poll(waits.hears, { timeout: 30_000 }).toEqual(expect.objectContaining({ content: "Floor 4 is laid." }));
    await say(page, "One press, and the question that waited is answered. The program goes on in the middle of its work.");
    await expect(page.getByText("Waits, because it asked its model as often as it may")).toHaveCount(0);
    await machine.did(attempt, errand.number, "All five floors are laid, and pushed.");
    await expect.poll(async () => (await owner.use("runs_get", { run: attempt.run })).run.state, { timeout: 30_000 }).toBe("succeeded");
  } finally {
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    await asSam(request, "agent_programs.remove", { name: "mosaic-coder" }).catch(() => undefined);
    mind.stop();
  }
});
