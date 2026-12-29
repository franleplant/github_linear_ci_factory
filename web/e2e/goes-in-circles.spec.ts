import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { member } from "./person";
import { Agent, open } from "./product";

test.use({ full: false });

const HINT = "The count of the cellar is on the blue sheet, so write 212.";
const ABOUT = ["Cork counter", "Cask planner", "Crate finder"];

test("agents that go in circles are one line, and are told what to do or ended", { tag: "@film" }, async ({ page, request, browser }) => {
  const owner = Agent.owner(request);
  const mind = new Mind((turn, messages): Line => {
    const told = JSON.stringify(messages);
    const ticket = /ticket:([a-z0-9]+) was assigned to you/.exec(told)?.[1] ?? "";
    const who = ABOUT.find((n) => told.includes(`You are ${n}.`)) ?? "";
    if (turn === 0) return { uses: [["use", { operation: "tickets.claim", input: { ticket } }]] };
    if (turn === 1) return { uses: [["plan", { milestones: [{ text: "Find the number", done: false }, { text: "Write it down", done: false }] }]] };
    const listens = who === "Crate finder" && told.includes("same answer each time");
    if (told.includes(HINT) || listens) {
      if (!told.includes('\\"tickets.finish\\"')) return { uses: [["use", { operation: "tickets.finish", input: { ticket, epoch: 1 } }]] };
      return { uses: [["finish", { outcome: "done", summary: "It is written down." }]] };
    }
    return { thought: `${who} reads the ticket once more.`, uses: [["use", { operation: "tickets.get", input: { ticket } }]] };
  }, 250);
  let provider: { id: string } | undefined;
  try {
    await owner.use("access_create_team", { handle: "cork-cellar", name: "Cork cellar" });
    provider = await owner.use("providers_connect", { kind: "compatible", name: "Models for the cork cellar", address: await mind.start(), models: [{ name: "cork-large", context: 200_000, output: 4000, costs: { input: 1, output: 200 } }] });
    const vera = await member(browser, "Vera Corkin");
    await owner.use("access_give", { place: "team:cork-cellar", to: { member: vera.id }, level: "write" });
    const to: { agent: string; ticket: string }[] = [];
    for (const name of ABOUT) {
      const agent = (await owner.use("agents_save", { text: `name = "${name}"\nmodel = "cork-large"\ninstructions = "You are ${name}."\ntools = ["tickets.*"]\nmay = { write = ["team:cork-cellar"] }\nlimits = { dollars = 40, requests = 900 }` })).agent.id as string;
      await owner.use("access_set_sponsor", { agent, sponsor: { member: vera.id } });
      to.push({ agent, ticket: (await owner.use("tickets_create", { team: "cork-cellar", title: `Numbers for ${name}`, unrelated: true })).id as string });
    }
    await owner.use("tickets_give_out", { to });
    const category = async (n: number): Promise<string> => (await owner.use("tickets_get", { ticket: to[n]!.ticket })).ticket.category as string;

    await page.context().addCookies(vera.cookies);
    await open(page, "home");
    const two = page.getByRole("link", { name: "2 tasks go in circles" });
    await expect(two).toBeVisible({ timeout: 60_000 });
    // The third did something else once it was told, so nobody was asked about it.
    await expect.poll(() => category(2)).toBe("done");
    await two.click();
    await expect(page.getByText("Cork counter reads the ticket once more.")).toBeVisible();
    await say(page, "Two agents read the same ticket again and again. One line says so, long before their money is gone.");
    await look(page);

    await page.getByRole("link", { name: "Decide about each" }).click();
    const planner = page.getByRole("listitem").filter({ hasText: "Cask planner" });
    await expect(planner).toContainText("Again and again: Ticket");
    await planner.getByRole("button", { name: /End it/ }).click();
    await expect(planner).toBeHidden();
    await say(page, "Vera ends one of them. Its ticket is free again.");
    await expect.poll(async () => (await owner.use("tickets_get", { ticket: to[1]!.ticket })).ticket.hold ?? null).toBeNull();

    await open(page, "home");
    await page.getByRole("link", { name: "Cork counter goes in circles" }).click();
    await page.getByRole("button", { name: "Tell it what to do" }).click();
    await page.getByLabel("What it should do now").fill(HINT);
    await look(page);
    await page.getByRole("button", { name: "Send" }).click();
    await expect.poll(() => category(0), { timeout: 60_000 }).toBe("done");
    await say(page, "The other one gets the number that it was missing, and finishes.");
    await open(page, "home");
    await expect(page.getByRole("link", { name: /in circles/ })).toHaveCount(0);
  } finally {
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});
