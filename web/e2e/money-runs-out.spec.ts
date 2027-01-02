// The money of a team is used up while three agents work for it. Whoever manages the team chooses in the inbox what
// goes on first, with a little more for this day, and the rest waits until that is done.
import { expect, test } from "./film";
import { type Line, Mind } from "./mind";
import { member } from "./person";
import { Agent, open } from "./product";

test.use({ video: "off", full: false });

test("whoever manages a team chooses what goes on when its money is used up", async ({ browser, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { handle: "fennel-yard", name: "Fennel yard" });
  const fay = await member(browser, "Fay Fennel");
  await boss.use("access_give", { place: "team:fennel-yard", to: { member: fay.id }, level: "manage" });
  let over = false;
  const mind = new Mind((turn): Line => {
    if (over) return { uses: [["finish", { outcome: "done", summary: "It is there." }]] };
    return { uses: [["plan", { milestones: Array.from({ length: 9 }, (_, n) => ({ text: `Part ${n + 1}`, done: n < Math.min(8, turn) })) }]] };
  }, 300);
  let provider: { id: string } | undefined;
  try {
    provider = await boss.use("providers_connect", { kind: "compatible", name: "Fennel models", key: "the-model-key", address: await mind.start(), models: [{ name: "fennel-large", context: 100_000, output: 4000, costs: { input: 3, output: 15 } }] });
    await boss.use("budgets_set", { budget: "team:fennel-yard", dollars: 0.3, days: 1 });
    const tickets: string[] = [];
    for (const [name, title, priority] of [["Aldo", "Sow the fennel", 3], ["Bice", "Sell the fennel", 0], ["Ciro", "Draw the fennel", 3]] as const) {
      const agent = (await boss.use("agents_save", { text: `name = "${name} Fennel"\nmodel = "fennel-large"\ninstructions = "Help."\ntools = ["tickets.*"]\nlimits = { requests = 1000 }\nmay = { write = ["team:fennel-yard"] }` })).agent.id;
      tickets.push((await boss.use("tickets_create", { team: "fennel-yard", title, description: "As always.", priority, unrelated: true, assignee: agent })).id);
    }
    const waits = async (): Promise<number> => (await boss.use("budgets_waiting", { budget: "team:fennel-yard" })).work.filter((w: { waits: boolean }) => w.waits).length;
    await expect.poll(waits, { timeout: 60_000 }).toBe(3);

    const context = await browser.newContext({ viewport: { width: 1280, height: 900 } });
    await context.addCookies(fay.cookies);
    const page = await context.newPage();
    // The ticket does not look as if somebody worked on it, and leads to what can be done.
    await open(page, `tickets/t/${tickets[0]}`);
    await expect(page.getByText("Aldo Fennel (agent) waits")).toBeVisible();
    await expect(page.getByRole("link", { name: "The budget of Fennel yard is used up" })).toBeVisible();

    await open(page, "home");
    await page.getByRole("link", { name: /3 pieces of work wait, because the budget of Fennel yard is used up/ }).click();
    const work = page.getByRole("list", { name: "What waits for money" });
    await expect(work.getByRole("listitem").first()).toContainText("Sell the fennel");
    await expect(work.getByRole("checkbox", { name: "Sell the fennel" })).toBeChecked();
    await expect(work.getByRole("checkbox", { name: "Sow the fennel" })).not.toBeChecked();
    await page.setViewportSize({ width: 320, height: 700 });
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    await page.setViewportSize({ width: 1280, height: 900 });
    await page.getByLabel(/More dollars, only until it starts again/).fill("0.5");
    await page.getByRole("button", { name: "Let this one go on" }).click();
    // The list is out of sight beside an open item, so only this says that the choice has arrived.
    await expect(page.getByText("It goes on.")).toBeVisible();
    await expect(page.getByRole("link", { name: /because the budget of Fennel yard/ })).toHaveCount(0);

    await open(page, `tickets/t/${tickets[0]}`);
    await expect(page.getByRole("link", { name: "The budget of Fennel yard goes to other work first" })).toBeVisible();
    // What goes on is said where budgets are, and nobody is asked to choose twice.
    await open(page, "workflows/budgets");
    await expect(work).toContainText("Goes on now");
    await expect(work.getByRole("checkbox")).toHaveCount(0);
    await page.getByRole("button", { name: "Choose again" }).click();
    await expect(work.getByRole("checkbox", { name: "Sell the fennel" })).toBeChecked();
    over = true;
    await expect.poll(waits, { timeout: 60_000 }).toBe(0);
    await open(page, `tickets/t/${tickets[0]}`);
    await expect(page.getByText("Aldo Fennel (agent) waits")).toHaveCount(0);
    await context.close();
  } finally {
    over = true;
    if (provider) await boss.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});
