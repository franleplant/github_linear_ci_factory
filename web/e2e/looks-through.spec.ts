import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { member } from "./person";
import { Agent, open } from "./product";

test.use({ full: false });

const WORK = [
  ["Wash the slabs", "All slabs are washed.\n\nThe grey ones needed two rounds."],
  ["Seal the steps", "The steps are sealed and dry."],
  ["Number the crates", "All crates have a number."],
  ["Oil the saw", "The saw is oiled."],
] as const;

test("one person looks through all that agents say is done, finishes what is good and sends one back", { tag: "@film" }, async ({ page, request, browser }) => {
  const owner = Agent.owner(request);
  const mind = new Mind((turn, messages): Line => {
    const all = JSON.stringify(messages);
    const n = Number(/You are hand (\d+)\./.exec(all)?.[1] ?? 0);
    const ticket = /ticket:([a-z0-9]+) was assigned to you/.exec(all)?.[1] ?? "";
    const use = (operation: string, input: object): Line => ({ uses: [["use", { operation, input }]] });
    if (turn === 0) return use("tickets.context", { ticket });
    const again = all.includes("The two by the gate have none.");
    if (n === 2 && turn === 1) return use("tickets.note", { ticket, epoch: again ? 2 : 1, progress: "Crates by the shed.", next: again ? "" : "Number the crates by the gate." });
    return { uses: [["finish", { outcome: "done", summary: again ? "The two by the gate have numbers now." : (WORK[n]?.[1] ?? "") }]] };
  }, 100);
  let provider: { id: string } | undefined;
  try {
    await owner.use("access_create_team", { handle: "travertine-yard", name: "Travertine yard" });
    provider = await owner.use("providers_connect", { kind: "compatible", name: "Models for the travertine yard", address: await mind.start(), models: [{ name: "travertine-large", context: 200_000, output: 4000, costs: { input: 3, output: 15 } }] });
    const tova = await member(browser, "Tova Mason");
    await owner.use("access_give", { place: "team:travertine-yard", to: { member: tova.id }, level: "manage" });
    await page.context().addCookies(tova.cookies);
    await open(page, "tickets/travertine-yard");
    const tickets: string[] = [];
    for (const [n, [title]] of WORK.entries()) {
      const text = `name = "Travertine hand ${n + 1}"\nmodel = "travertine-large"\ninstructions = "You are hand ${n}."\ntools = ["tickets.*"]\nmay = { write = ["team:travertine-yard"] }`;
      const agent = (await owner.use("agents_save", { text })).agent.id as string;
      await owner.use("access_set_sponsor", { agent, sponsor: { member: tova.id } });
      const ticket = (await owner.use("tickets_create", { team: "travertine-yard", title, unrelated: true })).id as string;
      tickets.push(ticket);
      await expect((await page.request.post("/api/v1/acme/tickets.give", { data: { ticket, agent } })).ok()).toBe(true);
    }
    const stands = async () => (await Promise.all(tickets.map(async (ticket) => (await owner.use("tickets_get", { ticket })).ticket.category as string))).join(" ");
    await expect.poll(stands, { timeout: 60_000 }).toBe("in_review in_review in_review in_review");

    await open(page, "");
    const line = page.getByRole("list", { name: "Look at this first" }).getByRole("link", { name: "4 agents say that 4 tickets are done" });
    await expect(line).toBeVisible();
    await expect(page.getByText("Look closely at 1")).toBeVisible();
    await say(page, "Four agents say that they are done. That is one line, and one of them needs a closer look.");
    await look(page);
    await line.click();

    const cards = page.locator("[data-each]");
    await expect(cards).toHaveCount(4);
    const odd = cards.first();
    await expect(odd).toHaveAccessibleName("Number the crates");
    await expect(odd.getByText("Something is left")).toBeVisible();
    await expect(odd.getByText("Number the crates by the gate.")).toBeVisible();
    await say(page, "It stands first. The agent says that all is done, and its own note says that something is left.");
    await look(page);
    await odd.getByRole("radio", { name: "Send back" }).check();
    await odd.getByLabel("What is wrong or missing").fill("The two by the gate have none.");
    await say(page, "Tova sends it back, and writes what is missing.");
    await cards.last().scrollIntoViewIfNeeded();
    await page.getByRole("button", { name: "Finish for the 3 seen" }).click();
    await look(page);
    await page.getByRole("button", { name: "Finish 3, send back 1" }).click();
    await expect.poll(stands).toMatch(/^done done \w+ done$/);
    await say(page, "The other three are finished in the same step.");

    await expect.poll(stands, { timeout: 60_000 }).toBe("done done in_review done");
    expect(mind.heard.some((h) => JSON.stringify(h.messages).includes("sent it back: The two by the gate have none."))).toBe(true);
    await open(page, "");
    await page.getByRole("list", { name: "Look at this first" }).getByRole("link", { name: "Number the crates" }).click();
    await expect(page.getByText("The two by the gate have numbers now.")).toBeVisible();
    await expect(page.getByText("The two by the gate have none.")).toBeVisible();
    await say(page, "The agent read that first. Now Tova sees what was missing before, and what it says about it.");
    await look(page);
    await page.getByRole("button", { name: "Finish", exact: true }).click();
    await expect.poll(stands).toBe("done done done done");
  } finally {
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});
