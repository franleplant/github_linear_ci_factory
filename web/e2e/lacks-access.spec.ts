import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { member } from "./person";
import { Agent, open } from "./product";

test.use({ full: false });

const NAMES = ["Glass cutter", "Frame maker", "Light keeper"];

test("agents that lack the same access wait for one answer, and go on by themselves", { tag: "@film" }, async ({ page, request, browser }) => {
  const owner = Agent.owner(request);
  const mind = new Mind((turn, messages): Line => {
    const told = JSON.stringify(messages);
    const ticket = /ticket:([a-z0-9]+) was assigned to you/.exec(told)?.[1] ?? "";
    const who = NAMES.find((n) => told.includes(`You are ${n}.`)) ?? "";
    const order: Line = { uses: [["use", { operation: "tickets.create", input: { team: "print-room", title: `Labels for ${who}`, unrelated: true } }]] };
    if (turn === 0) return order;
    if (turn === 1) return { uses: [["access", { place: "team:print-room", level: "write", why: `${who} has to order labels there.` }]] };
    if (/refused you this access/.test(told)) return { uses: [["finish", { outcome: "partly", summary: "The labels are not ordered, because a person refused the access.", not_done: ["Labels"] }]] };
    const rest: Line[] = [order, { uses: [["use", { operation: "tickets.claim", input: { ticket } }]] }, { uses: [["use", { operation: "tickets.finish", input: { ticket, epoch: 1 } }]] }];
    return rest[turn - 2] ?? { uses: [["finish", { outcome: "done", summary: "The labels are ordered." }]] };
  }, 10);
  let provider: { id: string } | undefined;
  try {
    for (const [handle, name] of [["glass-hall", "Glass hall"], ["print-room", "Print room"]]) await owner.use("access_create_team", { handle, name });
    provider = await owner.use("providers_connect", { kind: "compatible", name: "Models for the glass hall", address: await mind.start(), models: [{ name: "glass-large", context: 100_000, output: 4000 }] });
    const tove = await member(browser, "Tove Glas");
    for (const place of ["team:glass-hall", "team:print-room"]) await owner.use("access_give", { place, to: { member: tove.id }, level: "manage" });
    const agents: string[] = [];
    for (const name of NAMES) {
      const agent = (await owner.use("agents_save", { text: `name = "${name}"\nmodel = "glass-large"\ninstructions = "You are ${name}."\ntools = ["tickets.*"]\nmay = { write = ["team:glass-hall"] }` })).agent.id as string;
      await owner.use("access_set_sponsor", { agent, sponsor: { member: tove.id } });
      agents.push(agent);
    }
    const give = async (to: string[]): Promise<string[]> => {
      const all = [];
      for (const agent of to) all.push({ agent, ticket: (await owner.use("tickets_create", { team: "glass-hall", title: "Put up new labels", unrelated: true })).id as string });
      await owner.use("tickets_give_out", { to: all });
      return all.map((x) => x.ticket);
    };
    await page.context().addCookies(tove.cookies);
    await open(page, "home");

    const [first, ...others] = agents;
    await give([first!]);
    const one = page.getByRole("link", { name: /Glass cutter asks for write access to Print room/ });
    await expect(one).toBeVisible({ timeout: 30_000 });
    await one.click();
    await expect(page.getByText("Glass cutter has to order labels there.").first()).toBeVisible();
    await page.getByRole("button", { name: "Refuse", exact: true }).first().click();
    const form = page.getByRole("dialog");
    await form.getByRole("textbox").fill("I order labels for you.");
    await form.getByRole("button", { name: "Refuse", exact: true }).click();
    await expect(form).toBeHidden();
    await expect.poll(async () => JSON.stringify(mind.heard.at(-1)?.messages ?? []), { timeout: 30_000 }).toContain("I order labels for you.");
    await say(page, "An agent asked for access that it lacks. Tove refused it, and the agent was told why.");

    const tickets = await give(others);
    await open(page, "home");
    const line = page.getByRole("link", { name: /2 agents ask for write access to Print room/ });
    await expect(line).toBeVisible({ timeout: 30_000 });
    await line.click();
    for (const name of ["Frame maker", "Light keeper"]) await expect(page.getByText(`${name} has to order labels there.`).first()).toBeVisible();
    await expect(page.getByText("make and change things in Print room, not who has access to it").first()).toBeVisible();
    await say(page, "Two more lack the same. That is one line, with why each needs it and what it could do then.");
    await look(page);
    await page.getByRole("button", { name: "Give them access" }).click();
    for (const ticket of tickets) await expect.poll(async () => (await owner.use("tickets_get", { ticket })).ticket.category, { timeout: 60_000 }).toBe("done");
    await say(page, "One press, and both went on where they had stopped.");

    await open(page, "agents/asked");
    await page.getByRole("group").getByText("Refused", { exact: true }).click();
    await expect(page.getByText("Refused because: I order labels for you.")).toBeVisible();
    await look(page);
    await page.getByRole("button", { name: "Give it after all" }).click();
    await expect(page.getByText("No agent asks for access now.")).toBeVisible();
    await expect(page.getByRole("button", { name: "Give it after all" })).toBeHidden();
    await say(page, "What was refused stays in sight, and can still be given.");
  } finally {
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});
