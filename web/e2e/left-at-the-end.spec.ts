// What an agent leaves undone or takes for granted stands where its pull request is merged: in the inbox and on the
// page. There, one step makes a ticket of what is left, and one settles a guess.
import { expect, test } from "./film";
import { Code } from "./machine";
import { type Line, Mind } from "./mind";
import { member } from "./person";
import { Agent, open } from "./product";

test.use({ video: "off", full: false });

test("whoever merges the work of an agent sees what it left and guessed, and settles both there", async ({ browser, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { handle: "quince-yard", name: "Quince yard" });
  const vera = await member(browser, "Vera Quince");
  await boss.use("access_give", { place: "team:quince-yard", to: { member: vera.id }, level: "manage" });
  const code = await Code.create(boss, "quince-prices", { "price.txt": "2.5\n" });
  await boss.use("access_give", { place: `repo:${code.id}`, to: { member: vera.id }, level: "manage" });
  const ticket = (await boss.use("tickets_create", { team: "quince-yard", title: "Write quince prices with a comma", unrelated: true })).id as string;
  const branch = `${ticket}-comma`;
  code.push(branch, { "price.txt": "2,50\n" }, "Write a comma");
  let pull = 0;
  const use = (operation: string, input: object): Line => ({ uses: [["use", { operation, input }]] });
  const mind = new Mind((turn, messages): Line => {
    if (turn === 0) return use("pulls.create", { repo: code.id, branch, title: "Quince prices with a comma", description: "As asked.", closes: [ticket], unsure: {} });
    pull ||= Number(/"id\\*":(\d+)/.exec(JSON.stringify(messages.at(-1)))?.[1] ?? 0);
    if (turn === 1) return use("evidence.add_claim", { on: `pull:${pull}`, text: "The price has a comma." });
    const claim = /"id\\*":\\*"([a-z0-9-]+)/.exec(JSON.stringify(messages.at(-1)))?.[1];
    if (turn === 2) return use("evidence.not_shown", { on: `pull:${pull}`, claim, why: "No check reads the file." });
    return { uses: [["finish", { outcome: "done", summary: "Prices have a comma.", not_done: ["Quince prices in emails"], assumed: ["A dot goes into 1.250,00."] }]] };
  });
  let provider: { id: string } | undefined;
  try {
    provider = await boss.use("providers_connect", { kind: "compatible", name: "Quince models", key: "the-model-key", address: await mind.start(), models: [{ name: "quince-large", context: 100_000, output: 4000, costs: { input: 3, output: 15 } }] });
    const context = await browser.newContext();
    await context.addCookies(vera.cookies);
    const page = await context.newPage();
    const api = async (op: string, data: object) => {
      const r = await page.request.post(`/api/v1/acme/${op}`, { data });
      expect(r.ok(), await r.text()).toBe(true);
      return (await r.json()).output;
    };
    const agent = (await api("agents.save", { text: `name = "Quince writer"\nabout = "Writes."\nmodel = "quince-large"\ninstructions = "Help."\ntools = ["tickets.*", "pulls.*", "evidence.*"]\nmay = { write = ["team:quince-yard", "repo:${code.id}"] }` })).agent.id;
    await api("tickets.give", { ticket, agent });
    const need = async () => (await api("home.show", {})).needs.find((n: { about: string }) => pull > 0 && n.about === `pull:${pull}`);
    await expect.poll(async () => (await need())?.handed_in?.left, { timeout: 30_000 }).toEqual(["Quince prices in emails"]);

    await open(page, "home");
    await page.getByRole("link", { name: "Quince prices with a comma" }).first().click();
    await expect(page.getByText("No rule holds it back, but its agent says that something is left.")).toBeVisible();
    await expect(page.getByText("Quince prices in emails")).toBeVisible();
    await expect(page.getByText("A dot goes into 1.250,00.")).toBeVisible();
    await expect(page.getByRole("button", { name: "Finish" })).toHaveCount(0);

    await open(page, `pulls/${pull}`);
    const left = page.getByRole("region", { name: "Still to do" });
    await left.getByRole("button", { name: "Make it a ticket" }).click();
    await page.getByRole("dialog").getByRole("button", { name: "Create ticket" }).click();
    await expect(page.getByText("Made: Quince prices in emails")).toBeVisible();
    const guesses = page.getByRole("region", { name: "Assumptions" });
    await expect(guesses).toContainText("A dot goes into 1.250,00.");
    const at_end = (await api("pulls.get", { pull })).at_end;
    expect(at_end.assumed).toEqual(["A dot goes into 1.250,00."]);
    await expect(guesses.getByRole("button", { name: "Correct it" })).toBeVisible();
    await guesses.getByRole("button", { name: "That is right" }).click();
    await expect(page.getByText("1 assumption is settled")).toBeVisible();
    expect((await api("pulls.get", { pull })).at_end?.assumed ?? []).toEqual([]);
  } finally {
    if (provider) await boss.use("providers_disconnect", { provider: provider.id });
    await mind.stop();
  }
});
