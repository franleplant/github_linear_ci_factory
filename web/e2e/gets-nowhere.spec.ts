import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { member } from "./person";
import { Agent, open } from "./product";

test.use({ full: false });

const HINT = "The recipe is in the blue book, so write three spoons.";
const ABOUT = ["Brine mixer", "Brine taster"];

test("the overview says how far each agent is, and one whose plan stands still is told what to do", { tag: "@film" }, async ({ page, request, browser }) => {
  const owner = Agent.owner(request);
  const plan = (done: number) => ({ milestones: ["Find the recipe", "Mix it", "Write it down"].map((text, i) => ({ text, done: i < done })) });
  const mind = new Mind((turn, messages): Line => {
    const told = JSON.stringify(messages);
    const ticket = /ticket:([a-z0-9]+) was assigned to you/.exec(told)?.[1] ?? "";
    if (turn === 0) return { uses: [["use", { operation: "tickets.claim", input: { ticket } }]] };
    if (told.includes("You are Brine taster.")) {
      // It gets a part done now and then, and then thinks for long.
      if (turn % 8 === 1) return { uses: [["plan", plan((turn - 1) / 8)]] };
      return { thought: "I taste it.", uses: [["find", { words: `taste ${turn}` }]], thinks: turn > 18 ? 120_000 : 150 };
    }
    if (told.includes(HINT)) return { uses: [["finish", { outcome: "partly", summary: "Three spoons are written down." }]] };
    if (turn === 1) return { uses: [["plan", plan(0)]] };
    return { thought: "The recipe is not here. I look somewhere else.", uses: [["find", { words: `recipe ${turn}` }]], thinks: turn > 18 ? 4000 : 150 };
  });
  let provider: { id: string } | undefined;
  try {
    await owner.use("access_create_team", { handle: "brine-room", name: "Brine room" });
    provider = await owner.use("providers_connect", { kind: "compatible", name: "Models for the brine room", address: await mind.start(), models: [{ name: "brine-large", context: 200_000, output: 4000, costs: { input: 1, output: 200 } }] });
    const wilma = await member(browser, "Wilma Brinett");
    await owner.use("access_give", { place: "team:brine-room", to: { member: wilma.id }, level: "write" });
    const to: { agent: string; ticket: string }[] = [];
    for (const name of ABOUT) {
      const agent = (await owner.use("agents_save", { text: `name = "${name}"\nmodel = "brine-large"\ninstructions = "You are ${name}."\ntools = ["tickets.*"]\nmay = { write = ["team:brine-room"] }\nlimits = { dollars = 1.2, requests = 900 }` })).agent.id as string;
      await owner.use("access_set_sponsor", { agent, sponsor: { member: wilma.id } });
      to.push({ agent, ticket: (await owner.use("tickets_create", { team: "brine-room", title: `Salt for the ${name}`, unrelated: true })).id as string });
    }
    await owner.use("tickets_give_out", { to });

    await page.context().addCookies(wilma.cookies);
    await open(page, "home");
    const nowhere = page.getByRole("link", { name: "Brine mixer gets nowhere" });
    await expect(nowhere).toBeVisible({ timeout: 60_000 });
    await open(page, "agents");
    await expect(page.getByText("Gets nowhere, and needs to hear what to do")).toBeVisible();
    const work = page.getByRole("listitem").filter({ hasText: "Brine taster" });
    const part = page.getByRole("heading", { name: "At work" });
    await expect(part).toBeVisible();
    // The part can still open by itself while this looks, so it looks again before it goes on.
    await expect(async () => {
      if (!(await work.isVisible())) await part.click();
      await expect(work).toBeVisible({ timeout: 1000 });
    }).toPass();
    await expect(work).toContainText("Write it down");
    await expect(work).toContainText("2 of 3 done");
    await say(page, "Both agents are busy. One has two of three parts done. The other found something new to try each time, and got nowhere.");
    await look(page);

    await open(page, "home");
    await nowhere.click();
    await expect(page.getByText(/0 of 3 parts done in/)).toBeVisible();
    await page.getByRole("button", { name: "Tell it what to do" }).click();
    await page.getByLabel("What it should do now").fill(HINT);
    await page.getByRole("button", { name: "Send" }).click();
    await say(page, "Wilma tells it where the recipe is, and it finishes.");
    await open(page, "home");
    await expect(page.getByRole("link", { name: /gets nowhere/ })).toHaveCount(0);
  } finally {
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});
