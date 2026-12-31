import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { member } from "./person";
import { Agent, open, org } from "./product";

test.use({ full: false });

test("a person sees which finished work rests only on an agent's word", { tag: "@film" }, async ({ page, request, browser }) => {
  const owner = Agent.owner(request);
  const use = (operation: string, input: object): Line => ({ uses: [["use", { operation, input }]] });
  const mind = new Mind((turn, messages): Line => {
    const all = JSON.stringify(messages);
    const ticket = /ticket:([a-z0-9]+) was assigned to you/.exec(all)?.[1] ?? "";
    const does: Line[] = [use("tickets.claim", { ticket })];
    if (all.includes("You are Tin painter.")) does.push(use("tickets.note", { ticket, epoch: 1, progress: "Six of ten tins are painted.", next: "Paint the last four." }));
    if (all.includes("You are Tin writer.")) does.push(use("documents.create", { title: "Names for the tins", team: "toy-loft", text: "Red, blue, green." }));
    does.push(use("tickets.finish", { ticket, epoch: 1 }));
    return does[turn] ?? { uses: [["finish", { outcome: "done", summary: "The tins are done." }]] };
  }, 10);
  let provider: { id: string } | undefined;
  try {
    await owner.use("access_create_team", { handle: "toy-loft", name: "Toy loft" });
    provider = await owner.use("providers_connect", { kind: "compatible", name: "Models for the toy loft", address: await mind.start(), models: [{ name: "loft-large", context: 100_000, output: 4000, costs: { input: 1, output: 5 } }] });
    const mira = await member(browser, "Mira Voss");
    await owner.use("access_give", { place: "team:toy-loft", to: { member: mira.id }, level: "write" });
    const goal = (await owner.use("projects_create", { name: "Tins for the fair", teams: ["toy-loft"], lead: mira.id })).id as string;
    const of: Record<string, string> = {};
    const to: { agent: string; ticket: string }[] = [];
    for (const [name, title] of [["Tin counter", "Count the tins"], ["Tin painter", "Paint the tins"], ["Tin writer", "Name the tins"]] as const) {
      const agent = (await owner.use("agents_save", { text: `name = "${name}"\nmodel = "loft-large"\ninstructions = "You are ${name}."\ntools = ["tickets.*", "documents.*"]\nmay = { write = ["team:toy-loft"] }` })).agent.id as string;
      await owner.use("access_set_sponsor", { agent, sponsor: { member: mira.id } });
      of[title] = (await owner.use("tickets_create", { team: "toy-loft", title, project: goal, unrelated: true })).id as string;
      to.push({ agent, ticket: of[title] });
    }
    // Nobody has it yet, so the goal goes on.
    await owner.use("tickets_create", { team: "toy-loft", title: "Pack the tins", project: goal, unrelated: true });
    await page.context().addCookies(mira.cookies);
    const gave = await page.request.post(`/api/v1/${org}/tickets.give_out`, { data: { to } });
    expect(gave.ok(), await gave.text()).toBe(true);
    for (const { ticket } of to) await expect.poll(async () => (await owner.use("tickets_get", { ticket })).word?.last.said, { timeout: 60_000 }).toBeTruthy();

    await open(page, `plans/p/${goal}`);
    await expect(page.getByText("75% done")).toBeVisible();
    await page.getByRole("button", { name: /Done on an agent's word/ }).or(page.locator("summary", { hasText: "Done on an agent's word" })).first().click();
    const doubtful = page.getByRole("list", { name: "Done on an agent's word" });
    await expect(doubtful.getByRole("listitem")).toHaveCount(2);
    await expect(doubtful.getByRole("listitem").filter({ hasText: "Paint the tins" })).toContainText("Something is left");
    await expect(doubtful.getByRole("listitem").filter({ hasText: "Count the tins" })).toContainText("Only its agent says so");
    await say(page, "Three agents say that they are done. The goal says for which of them nothing else shows it.");
    await look(page);

    await open(page, `tickets/t/${of["Name the tins"]}`);
    await expect(page.getByRole("link", { name: /Names for the tins/ })).toBeVisible();
    await expect(page.getByRole("button", { name: "It is done" })).toHaveCount(0);
    await say(page, "One wrote a document, and its ticket leads there.");
    await look(page);

    await open(page, "home");
    const line = page.getByRole("link", { name: /Paint the tins/ }).first();
    await expect(line).toBeVisible();
    await say(page, "One says itself that something is left. Mira, who gave it the work, hears of that.");
    await look(page);
    await line.click();
    await expect(page.getByText("Tin painter finished this, and says that something is left.")).toBeVisible();
    await expect(page.getByText("Paint the last four.")).toBeVisible();
    await look(page);
    await page.getByRole("button", { name: "That is enough" }).click();
    await expect.poll(async () => (await owner.use("tickets_get", { ticket: of["Paint the tins"] })).word ?? null).toBeNull();
    await open(page, `tickets/t/${of["Paint the tins"]}`);
    await expect(page.getByRole("heading", { name: "Paint the tins" })).toBeVisible();
    await expect(page.getByRole("heading", { name: "Something is left" })).toHaveCount(0);
    await say(page, "Six tins are enough. Mira says so, and nobody is asked again.");
    await look(page);

    await open(page, `tickets/t/${of["Count the tins"]}`);
    await expect(page.getByRole("heading", { name: "Only its agent says that it is done" })).toBeVisible();
    await page.getByRole("button", { name: "Reopen" }).click();
    await page.getByRole("textbox", { name: "What is wrong or missing" }).fill("The tins on the shelf were left out.");
    await page.getByRole("checkbox", { name: "Give it back to Tin counter" }).uncheck();
    await page.locator("form").getByRole("button", { name: "Reopen" }).click();
    await expect(page.getByText("The tins on the shelf were left out.")).toBeVisible();
    await expect(page.getByRole("heading", { name: "Only its agent says that it is done" })).toHaveCount(0);
  } finally {
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});
