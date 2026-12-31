import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { member } from "./person";
import { Agent, asSam, open } from "./product";
import { Machine } from "./stand-in";

test.use({ full: false });

test("someone pauses the agents of a team to look, and they go on where they were", { tag: "@film" }, async ({ page, request, browser }) => {
  const owner = Agent.owner(request);
  const mind = new Mind((turn): Line => ({ thought: `Plank ${turn + 1} is caulked.`, uses: [] }), 100);
  let provider: { id: string } | undefined;
  try {
    await owner.use("access_create_team", { handle: "caulk-yard", name: "Caulk yard" });
    provider = await owner.use("providers_connect", { kind: "compatible", name: "Models for the caulk yard", address: await mind.start(), models: [{ name: "caulk-large", context: 200_000, output: 4000, costs: { input: 3, output: 15 } }] });
    const oona = await member(browser, "Oona Caulker");
    await owner.use("access_give", { place: "team:caulk-yard", to: { member: oona.id }, level: "manage" });
    await asSam(request, "agent_programs.set", { name: "caulk-coder", image: `registry.example.com/caulk/coder@sha256:${"7a".repeat(32)}`, command: "work", speaks: "compatible" });
    const text = `name = "Plank caulker"\nmodel = "caulk-large"\nprogram = "caulk-coder"\nhands = ["read", "change", "run"]\ninstructions = "You caulk planks."\ntools = ["tickets.*"]\nmay = { write = ["team:caulk-yard"] }\nlimits = { dollars = 5 }`;
    const agent = (await owner.use("agents_save", { text })).agent.id as string;
    await owner.use("access_set_sponsor", { agent, sponsor: { member: oona.id } });
    const machine = await Machine.attach(request, owner, "caulk-bench", "team:caulk-yard");
    const ticket = (await owner.use("tickets_create", { team: "caulk-yard", title: "Caulk the planks of the hull", unrelated: true })).id as string;
    await owner.use("tickets_give_out", { to: [{ agent, ticket }] });
    const attempt = await machine.take();
    const errand = await machine.errand(attempt);
    const messages: object[] = [{ role: "user", content: "Caulk the planks." }];
    const first = await machine.think(attempt, messages);
    await expect.poll(() => machine.thought(attempt, first)).toBeTruthy();

    await page.context().addCookies(oona.cookies);
    await open(page, "members/t/caulk-yard");
    await say(page, "An agent works for this team, in a program of its own. Someone wants to look at what it does before it goes on.");
    await page.getByRole("button", { name: "Details", exact: true }).click();
    await page.getByRole("button", { name: "Steer agent work" }).click();
    const dialog = page.getByRole("dialog", { name: "Steer agent work" });
    await expect(dialog.getByText("Their machines hold still for up to two hours")).toBeVisible();
    await dialog.getByLabel("Why").fill("I want to look at it first.");
    await look(page);
    await dialog.getByRole("button", { name: "Pause agent work" }).click();
    await expect.poll(() => machine.still(attempt), { timeout: 30_000 }).toBe(true);
    // The program does not know, and what it asks now waits.
    messages.push({ role: "assistant", content: "Plank 1 is caulked." }, { role: "user", content: "Go on." });
    const second = await machine.think(attempt, messages);

    await open(page, `workflows/run/${attempt.run}`);
    await expect(page.getByText(/Its machine holds still until .*, with everything on it\./)).toBeVisible();
    await say(page, "Its machine holds still, with every file on it. Nothing moves there until someone lets it.");
    await look(page);
    await machine.renew(attempt);
    expect(await machine.thought(attempt, second)).toBeUndefined();

    await open(page, "members/t/caulk-yard");
    await page.locator(".steering").getByRole("button", { name: "Resume agent work" }).click();
    await expect.poll(() => machine.still(attempt), { timeout: 30_000 }).toBe(false);
    await expect.poll(() => machine.thought(attempt, second), { timeout: 30_000 }).toEqual(expect.objectContaining({ content: "Plank 2 is caulked." }));
    await say(page, "One press, and it goes on in the middle of its work, on the same machine.");

    // Everything has to stop. Then no machine is kept.
    await asSam(request, "agents.stop_all", { place: "team:caulk-yard" });
    await open(page, `workflows/run/${attempt.run}`);
    await expect(page.getByText(/Its machine was given up .*, with everything that was not pushed\./)).toBeVisible();
    await say(page, "An emergency stop is different. It takes the machine away at once, and the page says so.");
    await look(page);
    await expect(machine.did(attempt, errand.number, "Done.")).rejects.toThrow();
    await asSam(request, "agents.lift_stop", { place: "team:caulk-yard" });
    await asSam(request, "runs.cancel", { run: attempt.run });
  } finally {
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    await asSam(request, "agent_programs.remove", { name: "caulk-coder" }).catch(() => undefined);
    mind.stop();
  }
});
