import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { member } from "./person";
import { Agent, open } from "./product";

test.use({ full: false });

const SAID: Record<string, string> = { "Tin presser": "The lids are pressed. I count them now.", "Lid maker": "The rims are bent. I look at the last ten.", "Can counter": "I lost count, and begin again." };

test("tasks that cost all they may are one line, and go on or end with one press", { tag: "@film" }, async ({ page, request, browser }) => {
  const owner = Agent.owner(request);
  const mind = new Mind((turn, messages): Line => {
    const told = JSON.stringify(messages);
    const ticket = /ticket:([a-z0-9]+) was assigned to you/.exec(told)?.[1] ?? "";
    const who = Object.keys(SAID).find((n) => told.includes(`You are ${n}.`)) ?? "";
    if (turn === 0) return { uses: [["use", { operation: "tickets.claim", input: { ticket } }]] };
    if (turn === 1) return { uses: [["plan", { milestones: [{ text: "Do it", done: who !== "Can counter" }, { text: "Check it", done: false }] }]] };
    // More than it can pay for at first, and less than with as much again.
    if (turn < 33) return { thought: SAID[who]!, uses: [["use", { operation: "tickets.get", input: { ticket } }]] };
    if (turn === 33) return { uses: [["use", { operation: "tickets.finish", input: { ticket, epoch: 1 } }]] };
    return { uses: [["finish", { outcome: "done", summary: "It is done." }]] };
  }, 10);
  let provider: { id: string } | undefined;
  try {
    await owner.use("access_create_team", { handle: "tin-yard", name: "Tin yard" });
    provider = await owner.use("providers_connect", { kind: "compatible", name: "Models for the tin yard", address: await mind.start(), models: [{ name: "tin-large", context: 100_000, output: 4000, costs: { input: 1, output: 200 } }] });
    const runa = await member(browser, "Runa Zinn");
    await owner.use("access_give", { place: "team:tin-yard", to: { member: runa.id }, level: "write" });
    const to: { agent: string; ticket: string }[] = [];
    for (const name of Object.keys(SAID)) {
      const agent = (await owner.use("agents_save", { text: `name = "${name}"\nmodel = "tin-large"\ninstructions = "You are ${name}."\ntools = ["tickets.*"]\nmay = { write = ["team:tin-yard"] }\nlimits = { dollars = 1 }` })).agent.id as string;
      await owner.use("access_set_sponsor", { agent, sponsor: { member: runa.id } });
      to.push({ agent, ticket: (await owner.use("tickets_create", { team: "tin-yard", title: `Tins for ${name}`, unrelated: true })).id as string });
    }
    await owner.use("tickets_give_out", { to });
    const category = async (n: number): Promise<string> => (await owner.use("tickets_get", { ticket: to[n]!.ticket })).ticket.category as string;

    await page.context().addCookies(runa.cookies);
    await open(page, "home");
    const three = page.getByRole("link", { name: "3 tasks cost all that they may" });
    await expect(three).toBeVisible({ timeout: 60_000 });
    await three.click();
    for (const said of Object.values(SAID)) await expect(page.getByText(said)).toBeVisible();
    await say(page, "Three agents spent all that one task may cost. One line says what came of the money.");
    await look(page);

    await page.getByRole("link", { name: "Decide about each" }).click();
    const lost = page.getByRole("listitem").filter({ hasText: "Can counter" });
    await expect(lost).toContainText("0 of 2 parts done");
    await lost.getByRole("button", { name: /End it/ }).click();
    await expect(lost).toBeHidden();
    await say(page, "One got nowhere, so Runa ends it. Its ticket is free again.");
    await look(page);
    await expect.poll(async () => (await owner.use("tickets_get", { ticket: to[2]!.ticket })).ticket.hold ?? null).toBeNull();

    await open(page, "home");
    await page.getByRole("link", { name: "2 tasks cost all that they may" }).click();
    await page.getByRole("button", { name: "Give each $1.00 more" }).click();
    for (const n of [0, 1]) await expect.poll(() => category(n), { timeout: 60_000 }).toBe("done");
    expect(await category(2)).not.toBe("done");
    await say(page, "The other two were nearly done. One press gives both more, and they finish.");
    await open(page, "home");
    await expect(page.getByRole("link", { name: /cost all that/ })).toHaveCount(0);
  } finally {
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});
