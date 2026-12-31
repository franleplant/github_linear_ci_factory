import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { member } from "./person";
import { Agent, asSam, open } from "./product";
import { Machine } from "./stand-in";

test.use({ full: false });

test("a person writes where an agent works, sees who reads it, and is heard by the work that is under way", { tag: "@film" }, async ({ page, request, browser }) => {
  const owner = Agent.owner(request);
  const mind = new Mind((turn): Line => ({ thought: `Tile ${turn + 1} is painted.`, uses: [] }), 100);
  let provider: { id: string } | undefined;
  try {
    await owner.use("access_create_team", { handle: "majolica-yard", name: "Majolica yard" });
    provider = await owner.use("providers_connect", { kind: "compatible", name: "Models for the majolica yard", address: await mind.start(), models: [{ name: "majolica-large", context: 200_000, output: 4000, costs: { input: 3, output: 15 } }] });
    const nela = await member(browser, "Nela Painter");
    const otto = await member(browser, "Otto Firing");
    for (const [who, level] of [[nela, "manage"], [otto, "write"]] as const) {
      await owner.use("access_give", { place: "team:majolica-yard", to: { member: who.id }, level });
    }
    await asSam(request, "agent_programs.set", { name: "majolica-coder", image: `registry.example.com/majolica/coder@sha256:${"9c".repeat(32)}`, command: "work", speaks: "compatible" });
    const text = `name = "Tile painter"\nmodel = "majolica-large"\nprogram = "majolica-coder"\nhands = ["read", "change", "run"]\ninstructions = "You paint tiles."\ntools = ["tickets.*"]\nmay = { write = ["team:majolica-yard"] }\nlimits = { dollars = 5 }`;
    const agent = (await owner.use("agents_save", { text })).agent.id as string;
    await owner.use("access_set_sponsor", { agent, sponsor: { member: nela.id } });
    const machine = await Machine.attach(request, owner, "majolica-bench", "team:majolica-yard");
    const ticket = (await owner.use("tickets_create", { team: "majolica-yard", title: "Paint the tiles of the stairs", unrelated: true })).id as string;
    await owner.use("tickets_give_out", { to: [{ agent, ticket }] });

    const attempt = await machine.take();
    const errand = await machine.errand(attempt);
    const messages: object[] = [{ role: "user", content: "Paint the tiles." }];
    const goesOn = async () => {
      const number = await machine.think(attempt, messages);
      await expect.poll(() => machine.thought(attempt, number), { timeout: 30_000 }).toBeTruthy();
      messages.push({ role: "user", content: "Go on." });
    };
    const knows = () => JSON.stringify(mind.heard.at(-1)!.messages);
    await goesOn();

    await page.context().addCookies(nela.cookies);
    await open(page, `tickets/t/${ticket}`);
    const line = page.locator(".hears");
    const box = page.getByRole("textbox", { name: "Write a comment" });
    const send = async (what: string) => {
      await box.fill(what);
      await page.getByRole("button", { name: "Send", exact: true }).click();
      await expect(page.locator(".message:not(.leaving)").filter({ hasText: what.replace(/^@\S+ /, "") })).toBeVisible();
    };
    await expect(line).toHaveText("Tile painter (agent) reads this too, unless you name someone.");
    await say(page, "An agent works on this ticket. The line below the box says that it reads what Nela writes here.");
    await send("Use the blue glaze for the edges.");
    await expect(line).toHaveText("Tile painter (agent) has not read your last message yet.");
    await look(page);
    await goesOn();
    expect(knows()).toContain("Use the blue glaze for the edges.");
    await expect(line).toContainText("Read your last message", { timeout: 30_000 });
    await say(page, "It read that before its next step. Nobody had to name it.");
    await look(page);

    await send("@otto-firing is the kiln free on Friday?");
    await goesOn();
    expect(knows()).not.toContain("is the kiln free");
    await say(page, "This one is for Otto, so the agent is not told.");

    await send("@tile-painter leave the last step white.");
    await expect(page.getByRole("link", { name: "1 reply" })).toBeVisible({ timeout: 30_000 });
    await goesOn();
    expect(knows()).toContain("leave the last step white");
    await say(page, "Naming it reaches the work that is under way, too. No second one begins.");
    expect((await owner.use("runs_list", { place: "team:majolica-yard" })).items).toHaveLength(1);

    // Under its run there is one box, and not one for the agent and one for people.
    await open(page, `agents/run/${attempt.run}`);
    await expect(line).toContainText("Tile painter (agent) reads this too");
    await expect(page.getByRole("textbox")).toHaveCount(1);
    await look(page);

    const his = await browser.newContext();
    await his.addCookies(otto.cookies);
    const other = await his.newPage();
    await open(other, `tickets/t/${ticket}`);
    await expect(other.locator(".hears")).toHaveText("Tile painter (agent) is at work, and reads this only if you name it.");
    await his.close();

    await machine.did(attempt, errand.number, "All tiles are painted.");
    await expect.poll(async () => (await owner.use("runs_get", { run: attempt.run })).run.state, { timeout: 30_000 }).toBe("succeeded");
    await expect(line).toHaveText("Tile painter (agent) is done here, and reads this only if you name it.");
    await say(page, "It is done now, and the line says so.");
  } finally {
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    await asSam(request, "agent_programs.remove", { name: "majolica-coder" }).catch(() => undefined);
    mind.stop();
  }
});
