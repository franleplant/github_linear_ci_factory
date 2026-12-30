import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { member } from "./person";
import { Agent, open } from "./product";

test.use({ full: false });

test("an agent whose model costs nothing is noticed by its requests, and waits for more of them instead of failing", { tag: "@film" }, async ({ page, request, browser }) => {
  const owner = Agent.owner(request);
  const mind = new Mind((turn, messages): Line => {
    const ticket = /ticket:([a-z0-9]+) was assigned to you/.exec(JSON.stringify(messages))?.[1] ?? "";
    if (turn === 0) return { uses: [["use", { operation: "tickets.claim", input: { ticket } }]] };
    if (turn === 1) return { uses: [["plan", { milestones: ["Count the rivets", "Write the number down"].map((text) => ({ text, done: false })) }]] };
    if (turn === 32) return { uses: [["use", { operation: "tickets.finish", input: { ticket, epoch: 1 } }]] };
    if (turn > 32) return { uses: [["finish", { outcome: "done", summary: "There are 412 rivets." }]] };
    // Slow enough to be seen at it, once whoever answers for it was asked.
    return { thought: "One more box of rivets.", uses: [["find", { words: `rivets in box ${turn}` }]], thinks: turn > 20 ? 1500 : 100 };
  });
  let provider: { id: string } | undefined;
  try {
    await owner.use("access_create_team", { handle: "rivet-room", name: "Rivet room" });
    provider = await owner.use("providers_connect", { kind: "compatible", name: "Models for the rivet room", address: await mind.start(), models: [{ name: "rivet-small", context: 200_000, output: 4000, costs: { input: 0, output: 0 } }] });
    const odile = await member(browser, "Odile Nietsch");
    await owner.use("access_give", { place: "team:rivet-room", to: { member: odile.id }, level: "write" });
    const agent = (await owner.use("agents_save", { text: `name = "Rivet counter"\nmodel = "rivet-small"\ninstructions = "You count rivets."\ntools = ["tickets.*"]\nmay = { write = ["team:rivet-room"] }\nlimits = { dollars = 5, requests = 30 }` })).agent.id as string;
    await owner.use("access_set_sponsor", { agent, sponsor: { member: odile.id } });
    const ticket = (await owner.use("tickets_create", { team: "rivet-room", title: "Count all rivets", unrelated: true })).id as string;
    await owner.use("tickets_give_out", { to: [{ agent, ticket }] });

    await page.context().addCookies(odile.cookies);
    await open(page, "home");
    const nowhere = page.getByRole("link", { name: "Rivet counter gets nowhere" });
    await expect(nowhere).toBeVisible({ timeout: 60_000 });
    await say(page, "This agent's model costs nothing, so no budget would ever stop it. It used half of its requests and has nothing to show.");
    await look(page);

    const waits = page.getByRole("link", { name: "Rivet counter asked its model as often as it may" });
    await expect(waits).toBeVisible({ timeout: 60_000 });
    await waits.click();
    await expect(page.getByText(/30 of 30 requests to its model used/)).toBeVisible();
    await say(page, "All its requests are used. The task is not lost: it waits, and says how far it is.");
    await look(page);
    await page.getByRole("button", { name: "Give 30 more requests" }).click();
    await expect.poll(async () => (await owner.use("tickets_get", { ticket })).ticket.category, { timeout: 60_000 }).toBe("done");
    await say(page, "One press gives it as many again, and it finishes.");
    await open(page, "home");
    await expect(page.getByRole("link", { name: /Rivet counter/ })).toHaveCount(0);
  } finally {
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});
