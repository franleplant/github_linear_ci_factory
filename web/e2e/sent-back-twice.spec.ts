import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { member } from "./person";
import { Agent, open, org } from "./product";

test.use({ full: false });

test("whoever comes back opens two finished tickets again and says once what was wrong", { tag: "@film" }, async ({ page, request, browser }) => {
  const owner = Agent.owner(request);
  const use = (operation: string, input: object): Line => ({ uses: [["use", { operation, input }]] });
  const mind = new Mind((turn, messages): Line => {
    const all = JSON.stringify(messages);
    const ticket = /ticket:([a-z0-9]+) was assigned to you/.exec(all)?.[1] ?? "";
    const summary = all.includes("You are Hull pricer.") ? "The hulls have prices. The deposit is not in them." : all.includes("You are Oar pricer.") ? "The oars have prices, without the deposit." : "The sails have prices. I left the deposit out.";
    return [use("tickets.claim", { ticket }), use("tickets.finish", { ticket, epoch: 1 })][turn] ?? { uses: [["finish", { outcome: "done", summary }]] };
  }, 10);
  let provider: { id: string } | undefined;
  try {
    await owner.use("access_create_team", { handle: "boat-shed", name: "Boat shed" });
    provider = await owner.use("providers_connect", { kind: "compatible", name: "Models for the boat shed", address: await mind.start(), models: [{ name: "shed-large", context: 100_000, output: 4000, costs: { input: 1, output: 5 } }] });
    const nell = await member(browser, "Nell Harbour");
    await owner.use("access_give", { place: "team:boat-shed", to: { member: nell.id }, level: "manage" });
    const goal = (await owner.use("projects_create", { name: "Boats for hire", teams: ["boat-shed"], lead: nell.id })).id as string;
    const of: Record<string, string> = {};
    const to: { agent: string; ticket: string }[] = [];
    for (const [name, title] of [["Oar pricer", "Price the oars"], ["Sail pricer", "Price the sails"], ["Hull pricer", "Price the hulls"]] as const) {
      const agent = (await owner.use("agents_save", { text: `name = "${name}"\nmodel = "shed-large"\ninstructions = "You are ${name}."\ntools = ["tickets.*"]\nmay = { write = ["team:boat-shed"] }` })).agent.id as string;
      await owner.use("access_set_sponsor", { agent, sponsor: { member: nell.id } });
      await owner.use("access_add_to_team", { team: "boat-shed", member: agent });
      of[title] = (await owner.use("tickets_create", { team: "boat-shed", title, project: goal, unrelated: true })).id as string;
      to.push({ agent, ticket: of[title] });
    }
    await page.context().addCookies(nell.cookies);
    const gave = await page.request.post(`/api/v1/${org}/tickets.give_out`, { data: { to } });
    expect(gave.ok(), await gave.text()).toBe(true);
    for (const { ticket } of to) await expect.poll(async () => (await owner.use("tickets_get", { ticket })).word?.last.said, { timeout: 60_000 }).toBeTruthy();

    await open(page, "home/away");
    await page.locator("summary", { hasText: "3 tickets finished" }).click();
    await expect(page.getByText("The sails have prices. I left the deposit out.")).toBeVisible();
    await expect(page.getByText("The oars have prices, without the deposit.")).toBeVisible();
    await say(page, "Nell was away. She reads how each ticket ended, and two are not what she wanted.");
    await look(page);

    const again = async (title: string, why: string) => {
      await open(page, `tickets/t/${of[title]}`);
      await page.getByRole("button", { name: "Reopen" }).click();
      await page.getByRole("textbox", { name: "What is wrong or missing" }).fill(why);
      await page.getByRole("checkbox", { name: /Give it back to/ }).uncheck();
      await page.locator("form").getByRole("button", { name: "Reopen" }).click();
      await expect(page.getByText("Why it was opened again")).toBeVisible();
    };
    await again("Price the oars", "Every price has to include the deposit.");
    await expect(page.getByRole("button", { name: "Correct for good" })).toBeVisible();
    await expect(page.locator(".agent-asked")).toHaveCount(0);

    await again("Price the sails", "Prices have to include the deposit.");
    const before = page.locator(".agent-asked");
    await expect(before).toContainText("You asked 1 agent for much the same before");
    await expect(before.getByRole("link", { name: /Price the oars/ })).toBeVisible();
    await say(page, "The second time, the ticket says that she asked another agent for the same.");
    await look(page);
    await before.getByRole("button", { name: "Say it once for all of them" }).click();
    await page.getByRole("dialog").getByRole("button", { name: "Choose where to keep it" }).click();
    await expect(page.getByRole("radio", { name: /All agents of .*Boat shed.*reaches 3 agents/ })).toBeChecked();
    await page.getByRole("button", { name: "Keep exactly this" }).click();
    await expect(page.getByText("People asked for it 2 times in the week before.")).toBeVisible();
    await say(page, "She says it once, and it reaches every agent of the team.");

    // The third was finished before anybody said it, and Nell did not notice it herself.
    const earlier = page.getByRole("group", { name: "Which are wrong?" });
    await expect(earlier.getByRole("checkbox")).toHaveCount(1);
    await expect(earlier.getByText("The hulls have prices. The deposit is not in them.")).toBeVisible();
    await say(page, "A third ticket was finished before that, and may have the same fault. What its agent said shows it.");
    await look(page);
    await earlier.getByRole("checkbox", { name: "Price the hulls" }).check();
    await page.getByRole("button", { name: "Have 1 done again" }).click();
    await expect(earlier).toHaveCount(0);
    await expect.poll(async () => (await owner.use("tickets_get", { ticket: of["Price the hulls"] })).ticket.reopened_why).toBe("Prices have to include the deposit.");
    await say(page, "It goes back to its agent, with the correction as the reason.");
    await look(page);
  } finally {
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});
