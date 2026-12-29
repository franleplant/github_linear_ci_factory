import { begin, expect, say, test } from "../film";
import { Code } from "../machine";
import { Agent, open, signIn, toInbox } from "../product";

test.use({ full: false });
test("what needs a person comes to the inbox", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  await signIn(page);
  const { id: me } = await boss.use("access_me", {});
  await boss.use("access_create_team", { name: "Packing", handle: "packing", visibility: "organization" });
  const porter = await Agent.join(request, "Packer", "packing", "Orders tins and labels, and keeps the packing list right");
  const add = async (title: string, more: object = {}) => (await boss.use("tickets_create", { team: "packing", title, ...more })).id as string;
  const tins = await add("Order tins for the spring harvest", { assignee: porter.id });
  await add("Choose the ribbon for gift boxes", { assignee: me });
  const { id: channel } = await boss.use("chat_create_channel", { name: "packing", purpose: "Tins, labels and boxes" });
  await boss.use("chat_add_members", { channel, members: [porter.id, me] });
  await porter.use("tickets_claim", { ticket: tins });
  const code = await Code.create(boss, "labels", { "label.txt": "name\nweight\n" });
  for (const who of [porter.id, me]) await boss.use("access_give", { place: `repo:${code.id}`, to: { member: who }, level: "write" });
  code.push("harvest", { "label.txt": "name\nweight\nharvest\n" }, "Print the harvest on every label");
  const { pull } = await porter.use("pulls_create", { unsure: { least_sure: ["Long names of gardens may need a smaller type"] }, repo: code.id, branch: "harvest", title: "Print the harvest on every label", description: "Customers ask when their tea was picked. The label says it now." });
  await porter.use("pulls_ask_review", { pull: pull.id, who: [{ member: me }] });
  const question = "The tins cost a fifth more this spring. Do we still order them?";
  await porter.use("decisions_ask", {
    conversation: `channel:${channel}`,
    question,
    options: [
      { label: "Order the same tins", consequence: "They arrive on Monday and cost 180 more" },
      { label: "Take paper bags this time", consequence: "Cheaper, but the tea keeps for half as long" },
    ],
    recommended: 0,
    ask: [me],
    about: [`ticket:${tins}`],
  });

  await open(page, "home");
  await expect(page.locator(".home-row", { hasText: question })).toBeVisible();
  begin(page);
  await say(page, "Agents do most of the work here. Sam's day starts with the inbox: only what needs a person.");
  await page.locator(".home-row", { hasText: question }).getByRole("link").first().click();
  const now = page.getByRole("article");
  await expect(now.getByRole("radio", { name: /^Order the same tins/ })).toBeChecked();
  await say(page, "This agent cannot decide about money. It asks, says what follows from each answer, and what it would do.");
  await now.getByRole("button", { name: /^Answer/ }).click();
  await expect(page.getByText("Answered: Order the same tins")).toBeVisible();
  await say(page, "One click, and the agent goes on.");
  await toInbox(page);
  await expect(page.locator(".home-row", { hasText: question })).toHaveCount(0);

  await page.getByRole("navigation", { name: "Main screens" }).getByRole("link", { name: /^Agents/ }).click();
  await say(page, "Under Agents, what looks odd comes first, such as changes nobody asked for. Then who is stuck, and who has nothing to do.");
  await say(page, "Whatever people do here, agents can do through MCP, with the same rules for both.");
});
