// A person changes their mind while agents work: they rewrite one ticket, cancel another, and give a third to another
// agent. They see beforehand whom that reaches, the agents hear of it where they work, and one step takes it back.
import { expect, test } from "./film";
import { type Line, Mind } from "./mind";
import { member } from "./person";
import { Agent, open } from "./product";

test.use({ video: "off", full: false });

test("whoever changes their mind sees whom it reaches, and the agents at work hear of it", async ({ browser, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { handle: "sorrel-yard", name: "Sorrel yard" });
  const rosa = await member(browser, "Rosa Sorrel");
  await boss.use("access_give", { place: "team:sorrel-yard", to: { member: rosa.id }, level: "manage" });
  let over = false;
  // They work until the script ends.
  const mind = new Mind((turn): Line => (over ? { uses: [["finish", { outcome: "done", summary: "It is there." }]] } : { uses: [["plan", { milestones: [{ text: `Part ${turn + 1}`, done: false }] }]] }), 400);
  let provider: { id: string } | undefined;
  try {
    provider = await boss.use("providers_connect", { kind: "compatible", name: "Sorrel models", key: "the-model-key", address: await mind.start(), models: [{ name: "sorrel-large", context: 100_000, output: 4000, costs: { input: 3, output: 15 } }] });
    const context = await browser.newContext();
    await context.addCookies(rosa.cookies);
    const page = await context.newPage();
    const api = async (op: string, data: object) => {
      const r = await page.request.post(`/api/v1/acme/${op}`, { data });
      expect(r.ok(), await r.text()).toBe(true);
      return (await r.json()).output;
    };
    const agents: string[] = [];
    for (const name of ["Vera", "Otto", "Nils"]) agents.push((await api("agents.save", { text: `name = "${name} Sorrel"\nabout = "Builds pages."\nmodel = "sorrel-large"\ninstructions = "Help."\ntools = ["tickets.*"]\nmay = { write = ["team:sorrel-yard"] }` })).agent.id);
    const [vera, otto, nils] = agents as [string, string, string];
    const make = async (title: string) => (await api("tickets.create", { team: "sorrel-yard", title, description: "In euros.", unrelated: true })).id as string;
    const price = await make("Show the sorrel prices");
    const form = await make("Build the sorrel order form");
    const pay = await make("Pay for sorrel by card");
    const photo = await make("Take photos of the sorrel");
    await api("tickets.link", { ticket: pay, kind: "blocked_by", other: form });
    const holder = async (ticket: string) => (await api("tickets.get", { ticket })).ticket.hold?.holder;
    for (const [ticket, agent] of [[price, vera], [form, otto], [photo, nils]] as const) {
      await api("tickets.give", { ticket, agent });
      await expect.poll(() => holder(ticket)).toBe(agent);
    }

    // She rewrites the first. The form says who is told, and the agent hears of it while it works.
    const dialog = page.getByRole("dialog");
    const details = async (ticket: string, action: string) => {
      await open(page, `tickets/t/${ticket}`);
      const button = page.getByRole("button", { name: action, exact: true });
      // Whoever opened the details finds them open on the next ticket too.
      await expect(async () => {
        if (!(await button.isVisible())) await page.getByRole("button", { name: "Details" }).click();
        await expect(button).toBeVisible({ timeout: 1000 });
      }).toPass();
      await button.click();
      await expect(dialog).toBeVisible();
    };
    await details(price, "Edit");
    await expect(dialog).toContainText("Vera Sorrel works on this, and is told at once if its text changes.");
    await dialog.getByLabel("Title").fill("Show the sorrel prices in dollars");
    await dialog.getByRole("button", { name: "Save" }).click();
    await expect.poll(() => mind.heard.some((h) => JSON.stringify(h.messages).includes(`ticket:${price} was changed while you work on it: its title.`))).toBe(true);

    // She cancels the second, and sees first who stops and what goes on without it.
    await details(form, "Cancel ticket");
    await expect(dialog).toContainText("Otto Sorrel stops working on it.");
    await expect(dialog).toContainText("This no longer waits for it: Pay for sorrel by card.");
    await page.setViewportSize({ width: 320, height: 700 });
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    await page.setViewportSize({ width: 1280, height: 720 });
    await dialog.getByLabel("Why it is not needed").fill("The shop system has one.");
    await dialog.getByRole("button", { name: "Cancel ticket" }).click();
    const state = async (run: string) => (await api("runs.get", { run })).run.state;
    const run = (await api("tickets.get", { ticket: form })).given.run;
    await expect.poll(() => state(run)).toBe("cancelled");
    // One step takes that back, and the same agent goes on.
    await page.getByRole("button", { name: "Undo" }).click();
    await expect.poll(() => holder(form)).toBe(otto);

    // Another agent does the third.
    await details(photo, "Give to another agent");
    await expect(dialog).toContainText("Nils Sorrel stops working on it.");
    await dialog.getByLabel("Who does it instead").selectOption({ label: "Vera Sorrel" });
    await dialog.getByLabel("Why").fill("Vera has the camera.");
    await dialog.getByRole("button", { name: "Give", exact: true }).click();
    await expect.poll(() => holder(photo)).toBe(vera);
    await expect(page.locator(".notice", { hasText: "Why someone else has it now" })).toContainText("Vera has the camera.");

    // Nothing of what she did herself waits for her.
    expect((await api("home.show", {})).needs).toEqual([]);
    await context.close();
  } finally {
    over = true;
    if (provider) await boss.use("providers_disconnect", { provider: provider.id });
    await mind.stop();
  }
});
