import { expect, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { member } from "./person";
import { Agent, asSam, open, signIn } from "./product";

test.use({ video: "off", full: false });

test("someone who takes over many agents finds what waits and what they can do", async ({ page, browser, request }) => {
  const owner = Agent.owner(request);
  const mind = new Mind((turn, messages): Line => {
    const ticket = /ticket:([a-z0-9]+) was assigned to you/.exec(JSON.stringify(messages))?.[1] ?? "";
    if (turn === 0) return { uses: [["use", { operation: "tickets.claim", input: { ticket } }]] };
    if (turn === 1) return { uses: [["ask", { question: "How hot should the raku firing be?", options: [{ label: "980 degrees" }, { label: "1020 degrees" }] }]] };
    if (turn === 2) return { uses: [["use", { operation: "tickets.finish", input: { ticket, epoch: 1 } }]] };
    return { uses: [["finish", { outcome: "done", summary: "It is fired." }]] };
  }, 10);
  const provider = await owner.use("providers_connect", { kind: "compatible", name: "Raku models", key: "the-raku-model-key", address: await mind.start(), models: [{ name: "raku-large", context: 100_000, output: 4000 }] });
  try {
    await owner.use("access_create_team", { handle: "raku-yard", name: "Raku yard" });
    await owner.use("access_create_team", { handle: "raku-recipes", name: "Raku recipes", visibility: "private" });
    const [una, vito] = [await member(browser, "Una Raku"), await member(browser, "Vito Clay")];
    const give = (team: string, id: string) => owner.use("access_give", { place: `team:${team}`, to: { member: id }, level: "write" });
    for (const p of [una, vito]) await give("raku-yard", p.id);
    await give("raku-recipes", una.id);
    const agents: string[] = [];
    for (const [name, team] of [["Raku firer", "raku-yard"], ["Raku mixer", "raku-recipes"]] as const) {
      const made = await owner.use("agents_save", { text: `name = "${name}"\nmodel = "raku-large"\ninstructions = "Help."\ntools = ["tickets.*"]\nmay = { write = ["team:${team}"] }` });
      agents.push(made.agent.id);
      await give(team, made.agent.id);
      await owner.use("access_set_sponsor", { agent: made.agent.id, sponsor: { member: una.id } });
    }
    const hers = await browser.newContext();
    await hers.addCookies(una.cookies);
    const org = process.env.E2E_ORG ?? "acme";
    const asUna = async (op: string, data: object) => {
      const r = await hers.request.post(`${process.env.E2E_URL}/api/v1/${org}/${op}`, { data });
      expect(r.ok(), await r.text()).toBe(true);
      return (await r.json()).output;
    };
    // She wrote it herself, so she is the one who is asked what it means.
    const ticket = (await asUna("tickets.create", { team: "raku-yard", title: "Fire the raku bowls", unrelated: true })).id;
    await asUna("tickets.give_out", { to: [{ agent: agents[0], ticket }] });
    await expect.poll(async () => (await owner.use("decisions_list", { by: `member:${agents[0]}` })).items.length).toBe(1);
    await hers.close();

    await signIn(page);
    await open(page, `members/m/${una.id}`);
    await say(page, "Una answers for two agents and leaves. One of them waits for her answer.");
    await page.getByRole("button", { name: "Details" }).click();
    await page.getByRole("button", { name: "Remove from organization" }).click();
    const dialog = page.getByRole("alertdialog");
    await dialog.getByRole("combobox", { name: "Who answers for them from now on" }).fill("Vito");
    await page.getByRole("option", { name: "Vito Clay" }).click();
    await expect(dialog).toContainText("1 agent would lose access, because Vito Clay has less:");
    await expect(dialog.getByRole("listitem").filter({ hasText: "Raku recipes" })).toContainText("Write becomes No access");
    await dialog.getByRole("checkbox", { name: "Give Vito Clay the same access there" }).check();
    await say(page, "Vito has less access than she had. One tick gives them the same.");
    await dialog.getByRole("textbox", { name: "Why" }).fill("Una moved to another studio.");
    await dialog.getByRole("button", { name: "Remove from organization" }).click();
    await expect(dialog).toBeHidden();

    const his = await browser.newContext();
    await his.addCookies(vito.cookies);
    const p = await his.newPage();
    await open(p, "home");
    await expect(p.getByText("How hot should the raku firing be?").first()).toBeVisible();
    await say(p, "The question is Vito's now, and the agent goes on once it is answered.");
    await open(p, `members/m/${una.id}`);
    const list = p.getByRole("list", { name: "Agents that Una Raku had" });
    await expect(list.getByRole("listitem")).toHaveCount(2);
    await expect(p.getByText("Some can do less than before")).toHaveCount(0);
    await p.setViewportSize({ width: 320, height: 700 });
    expect(await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    await his.close();
    // Nothing of it is left to Sam.
    expect((await asSam(request, "access_member", { member: agents[1] })).output.paused).toBe(false);
  } finally {
    mind.stop();
    await owner.use("providers_disconnect", { provider: provider.id });
  }
});
