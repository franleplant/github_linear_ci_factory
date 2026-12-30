import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { member } from "./person";
import { Agent, open, org } from "./product";

test.use({ full: false });

test("a person opens a ticket again, and what was built on it does not go on as if nothing happened", { tag: "@film" }, async ({ page, request, browser }) => {
  const owner = Agent.owner(request);
  const use = (operation: string, input: object, thinks?: number): Line => ({ uses: [["use", { operation, input }]], ...(thinks && { thinks }) });
  const mind = new Mind((turn, messages): Line => {
    const all = JSON.stringify(messages);
    const ticket = /ticket:([a-z0-9]+) was assigned to you/.exec(all)?.[1] ?? "";
    // It holds the ticket a second time once it was told to begin anew.
    const epoch = Number(/\\*"epoch\\*":\s*(\d+)/.exec(all)?.[1] ?? 1);
    if (turn === 0) return use("tickets.claim", { ticket });
    const told = all.includes("has to wait again");
    const isAtWork = all.includes("You are Stall painter.") && epoch === 1;
    if (isAtWork && !told && turn < 6) return use("tickets.note", { ticket, epoch, progress: `Sign ${turn} is painted with the prices.` }, 8000);
    if (isAtWork && told) return { uses: [["finish", { outcome: "partly", summary: "The signs have the old prices.", not_done: ["Signs with the new prices"] }]] };
    if (turn === 1) return use("tickets.note", { ticket, epoch, progress: "It is written down." });
    if (turn === 2) return use("tickets.finish", { ticket, epoch });
    return { uses: [["finish", { outcome: "done", summary: "It is done." }]] };
  }, 10);
  let provider: { id: string } | undefined;
  try {
    await owner.use("access_create_team", { handle: "fair-stall", name: "Fair stall" });
    provider = await owner.use("providers_connect", { kind: "compatible", name: "Models for the fair stall", address: await mind.start(), models: [{ name: "fair-large", context: 100_000, output: 4000, costs: { input: 1, output: 5 } }] });
    const jona = await member(browser, "Jona Brandt");
    await owner.use("access_give", { place: "team:fair-stall", to: { member: jona.id }, level: "write" });
    const goal = (await owner.use("projects_create", { name: "A stall at the fair", teams: ["fair-stall"], lead: jona.id })).id as string;
    const of: Record<string, string> = {};
    const agents: Record<string, string> = {};
    await page.context().addCookies(jona.cookies);
    const jonas = async (operation: string, data: object) => {
      const did = await page.request.post(`/api/v1/${org}/${operation}`, { data });
      expect(did.ok(), await did.text()).toBe(true);
    };
    const stands = async (title: string) => (await owner.use("tickets_get", { ticket: of[title] })).ticket;
    for (const [name, title] of [["Stall pricer", "Work out what a jar costs"], ["Stall writer", "Write the price list"], ["Stall painter", "Paint the signs"]] as const) {
      agents[title] = (await owner.use("agents_save", { text: `name = "${name}"\nmodel = "fair-large"\ninstructions = "You are ${name}."\ntools = ["tickets.*"]\nmay = { write = ["team:fair-stall"] }` })).agent.id as string;
      await owner.use("access_set_sponsor", { agent: agents[title], sponsor: { member: jona.id } });
      const base = of["Work out what a jar costs"];
      of[title] = (await owner.use("tickets_create", { team: "fair-stall", title, project: goal, unrelated: true, ...(base && { blocked_by: [base] }) })).id as string;
      await jonas("tickets.give", { ticket: of[title], agent: agents[title] });
      await expect.poll(async () => (await stands(title)).category, { timeout: 60_000 }).toBe(title === "Paint the signs" ? "in_progress" : "done");
    }

    await open(page, `tickets/t/${of["Work out what a jar costs"]}`);
    await page.getByRole("button", { name: "Reopen" }).click();
    await expect(page.getByText("2 tickets come after this.")).toBeVisible();
    await page.getByRole("textbox", { name: "What is wrong or missing" }).fill("The jars themselves were not counted.");
    await expect(page.getByRole("checkbox", { name: "Give it back to Stall pricer" })).toBeChecked();
    // Jona does this one alone, so that there is time to see what waits for it.
    await page.getByRole("checkbox", { name: "Give it back to Stall pricer" }).uncheck();
    await say(page, "The prices are wrong, and two more agents have built on them. Jona opens the ticket again and says why.");
    await look(page);
    await page.locator("form").getByRole("button", { name: "Reopen" }).click();
    await expect(page.getByText("Why it was opened again")).toBeVisible();
    await expect(page.getByText("The jars themselves were not counted.")).toBeVisible();

    await open(page, "home");
    await page.getByRole("link", { name: /Write the price list/ }).first().click();
    await expect(page.getByText("“Work out what a jar costs” was opened again. This was built on it, and finished before that.")).toBeVisible();
    await expect(page.getByText("The jars themselves were not counted.")).toBeVisible();
    await say(page, "The price list was finished already. Jona is asked if it still holds.");
    await look(page);

    await open(page, `plans/p/${goal}`);
    await page.locator("summary", { hasText: "Built on something that was opened again" }).or(page.getByRole("button", { name: /Built on something that was opened again/ })).first().click();
    await expect(page.getByRole("list", { name: "Built on something that was opened again" }).getByRole("listitem")).toHaveCount(1);
    await say(page, "Its goal says so too.");
    await look(page);

    // The painter hears it, stops, and keeps the ticket for later. Nobody has to give it again.
    await expect.poll(async () => (await stands("Paint the signs")).category, { timeout: 60_000 }).toBe("not_started");
    expect((await stands("Paint the signs")).assignee).toBe(agents["Paint the signs"]);
    await open(page, "home");
    await expect(page.getByRole("link", { name: /Write the price list/ }).first()).toBeVisible();
    await expect(page.getByRole("link", { name: /Paint the signs/ })).toHaveCount(0);
    await page.getByRole("link", { name: /Write the price list/ }).first().click();
    await page.getByRole("button", { name: "Have it done again" }).click();
    await expect.poll(async () => (await stands("Write the price list")).category).toBe("not_started");

    await jonas("tickets.claim", { ticket: of["Work out what a jar costs"] });
    await jonas("tickets.finish", { ticket: of["Work out what a jar costs"], epoch: (await stands("Work out what a jar costs")).hold.epoch });
    for (const title of ["Paint the signs", "Write the price list"]) await expect.poll(async () => (await stands(title)).category, { timeout: 60_000 }).toBe("done");
    await open(page, `tickets/t/${of["Paint the signs"]}`);
    await expect(page.getByText("Done").first()).toBeVisible();
    await say(page, "Once the prices are right, both agents begin again by themselves.");
    await look(page);
  } finally {
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});
