// Someone is about to give a ticket to an agent, and the ticket says what stands against it, each with the step that
// settles it.
import { expect, test } from "./film";
import { Code } from "./machine";
import { type Line, Mind } from "./mind";
import { member } from "./person";
import { Agent, open, signIn } from "./product";

test.use({ video: "off", full: false });

test("what stands against giving a ticket to an agent is settled on the ticket", async ({ browser, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { handle: "teasel-yard", name: "Teasel yard" });
  const tess = await member(browser, "Tess Teasel");
  await boss.use("access_give", { place: "team:teasel-yard", to: { member: tess.id }, level: "manage" });
  const code = await Code.create(boss, "teasel-comb", { "comb.md": "Comb\n" });
  await boss.use("access_give", { place: `repo:${code.id}`, to: { member: tess.id }, level: "manage" });
  const mind = new Mind((turn): Line => ({ uses: [["plan", { milestones: [{ text: `Part ${turn + 1}`, done: false }] }]] }), 400);
  let provider: { id: string } | undefined;
  try {
    provider = await boss.use("providers_connect", { kind: "compatible", name: "Teasel models", key: "the-model-key", address: await mind.start(), models: [{ name: "teasel-large", context: 100_000, output: 4000, costs: { input: 3, output: 15 } }] });
    const agents: string[] = [];
    for (const name of ["Arno", "Bela"]) agents.push((await boss.use("agents_save", { text: `name = "${name} Teasel"\nmodel = "teasel-large"\ninstructions = "Help."\ntools = ["tickets.*"]\nmay = { write = ["team:teasel-yard"] }` })).agent.id);
    const make = async (title: string, more: object) => (await boss.use("tickets_create", { team: "teasel-yard", title, unrelated: true, ...more })).id as string;
    const first = await make("Dry the teasel heads", { description: "In the barn.", assignee: agents[0] });
    const same = await make("Dry teasel heads", { description: "Before the rain." });
    const bare = await make("Improve the teasel field", {});
    const comb = await make("Make the comb wider", { description: "By a hand.", repositories: [code.id] });

    const context = await browser.newContext({ viewport: { width: 1280, height: 900 } });
    await context.addCookies(tess.cookies);
    const page = await context.newPage();
    const against = page.getByRole("list", { name: "Before you give it" });
    const names = async () => {
      await page.getByRole("button", { name: "Give to an agent" }).click();
      const all = await page.getByRole("menuitem").allTextContents();
      await page.keyboard.press("Escape");
      return all;
    };

    await open(page, `tickets/t/${same}`);
    await expect(against).toContainText("Seems to ask for the same as one that");
    await expect(against.getByRole("link", { name: "Dry the teasel heads" })).toBeVisible();
    expect(await names()).toEqual(["Bela Teasel", "Arno Teaselhas 1 ticket"]);
    await against.getByRole("button", { name: "Both are needed" }).click();
    await expect(against).toHaveCount(0);

    await open(page, `tickets/t/${bare}`);
    await against.getByRole("button", { name: "Say what should be done" }).click();
    await page.getByRole("textbox", { name: "What should be done" }).fill("Sow two more rows.");
    await page.getByRole("button", { name: "Save" }).click();
    await expect(against).toHaveCount(0);
    await expect(page.getByText("Sow two more rows.")).toBeVisible();

    await open(page, `tickets/t/${comb}`);
    await expect(against).toContainText("No agent here can change");
    await page.setViewportSize({ width: 320, height: 700 });
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    await page.setViewportSize({ width: 1280, height: 900 });
    await against.getByRole("button", { name: "Let one change it" }).click();
    await page.getByLabel("Which agent may change it").selectOption({ label: "Bela Teasel" });
    await page.getByRole("button", { name: "Give access" }).click();
    await expect(against).toHaveCount(0);
    await expect(async () => expect((await names())[0]).toBe("Bela Teasel")).toPass();

    // The only one that can do it is paused. Whoever answers for it lets it go on there, and anyone else sees why.
    await boss.use("agents_pause", { agent: agents[1], why: "To look at what it does" });
    await expect(against).toContainText(/Bela Teasel.* can do this, but is paused/);
    await expect(against).not.toContainText("No agent here can change");
    await expect(against.getByRole("link", { name: "See why" })).toBeVisible();
    const sam = await (await browser.newContext({ viewport: { width: 320, height: 700 } })).newPage();
    await signIn(sam, `tickets/t/${comb}`);
    await sam.getByRole("list", { name: "Before you give it" }).getByRole("button", { name: "Let agent go on" }).click();
    await expect(against).toHaveCount(0);
    await sam.context().close();
    await boss.use("tickets_cancel", { ticket: first, reason: "The script is over." });
    await context.close();
  } finally {
    if (provider) await boss.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});
