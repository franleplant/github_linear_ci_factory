// Someone who comes back to a channel that agents write in all day (CHAT-10, NAV-2): what people wrote and
// what names the reader is there, and what somebody asked is answered from Now.
import { expect, test } from "./film";
import { member } from "./person";
import { Agent, asSam, org } from "./product";

test.use({ video: "off", full: false });

test("a question behind many messages of agents is seen, and answered from Now", async ({ page, request, browser }) => {
  test.setTimeout(120_000);
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Saddlers", handle: "saddlers", visibility: "organization" });
  const { id, cookies } = await member(browser, "Runa Holm");
  const agents = [await Agent.join(request, "Stitch counter", "saddlers"), await Agent.join(request, "Hide buyer", "saddlers")];
  const { id: channel } = await boss.use("chat_create_channel", { name: "saddle-room", members: [id, ...agents.map((a) => a.id)] });
  const at = `channel:${channel}`;
  const report = async (n: number, where = at) => {
    for (let i = 0; i < n; i++) await (agents[i % 2] as Agent).use("chat_post", { conversation: where, text: `Counted shelf ${i + 1}.` });
  };
  const say = (text: string, conversation = at) => asSam(request, "chat_post", { conversation, text });
  await report(24);
  await say("The tannery closes on Friday.");
  await say(`@member:${id} how many girths do we need?`);
  await report(1);

  await page.context().addCookies(cookies);
  await page.goto(`/${org}/chat/unread`);
  const pile = page.locator(".pile", { hasText: "#saddle-room" });
  await expect(pile.getByText("The tannery closes on Friday.")).toBeVisible();
  await expect(pile.locator(".excerpt", { hasText: "how many girths do we need?" }).getByText("For you")).toBeVisible();
  await expect(pile.getByText("Counted shelf 1.", { exact: true })).toBeHidden();
  await pile.getByText("25 messages from agents").click();
  await expect(pile.getByText("Counted shelf 1.", { exact: true }).first()).toBeVisible();
  await expect(pile.getByRole("link", { name: "7 more in the conversation" })).toBeVisible();

  // On Now it says who asks what, and the answer goes under the question.
  await page.goto(`/${org}/home`);
  const row = page.getByRole("list", { name: "People wait for you" }).locator(".home-row", { hasText: "saddle-room" });
  await expect(row).toContainText("how many girths do we need?");
  await expect(row).not.toContainText("Runa Holm");
  await row.getByRole("link").click();
  const open = page.getByRole("article");
  await open.getByRole("textbox", { name: "Your answer" }).fill("Twelve, and two long ones.");
  await page.screenshot({ path: "../evidence-out/catch-up-now.png" });
  await page.keyboard.press("Enter");
  await expect(row).toHaveCount(0);

  // The question is settled. What else is new there is not taken for read.
  await page.goto(`/${org}/chat/unread`);
  await expect(pile.getByText("27 new")).toBeVisible();
  await expect(pile.getByText("For you")).toHaveCount(0);

  // In the channel the reports of the two agents are one line, and Catch up names the person.
  await page.goto(`/${org}/chat/c/${channel}?show=catch-up`);
  const said = page.getByRole("log");
  await expect(said.getByText("The tannery closes on Friday.")).toBeVisible();
  const fold = said.getByRole("button", { name: "Show 21 earlier messages from agents" });
  await expect(fold).toBeVisible();
  const up = page.locator(".catch-up");
  await expect(up).toContainText(/2 messages from Sam.*25 from agents and workflows/);
  await expect(up).toContainText("The tannery closes on Friday.");
  await expect(up).toContainText("Runa Holm how many girths");
  await page.screenshot({ path: "../evidence-out/catch-up-channel.png" });
  await fold.click();
  await expect(said.getByText("Counted shelf 1.", { exact: true }).first()).toBeVisible();
});

test("of many replies by agents in a thread, a person's and the newest are open", async ({ page, request, browser }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Farriers", handle: "farriers", visibility: "organization" });
  const { id, cookies } = await member(browser, "Bela Krone");
  const agent = await Agent.join(request, "Hoof reader", "farriers");
  const { id: channel } = await boss.use("chat_create_channel", { name: "forge-yard", members: [id, agent.id] });
  const { message } = await boss.use("chat_post", { conversation: `channel:${channel}`, text: "Which shoes wear out first?" });
  const thread = `thread:${message.id}`;
  // Whoever is named in a thread follows it.
  await asSam(request, "chat_post", { conversation: thread, text: `@member:${id} this is for your order.` });
  for (let n = 1; n < 6; n++) await agent.use("chat_post", { conversation: thread, text: `Looked at horse ${n}.` });
  await asSam(request, "chat_post", { conversation: thread, text: "The front ones, I would say." });
  await agent.use("chat_post", { conversation: thread, text: "The front ones, on nine of ten horses." });

  await page.context().addCookies(cookies);
  await page.goto(`/${org}/chat/unread`);
  const pile = page.locator(".pile", { hasText: "Which shoes wear out first?" });
  await expect(pile.getByText("8 new")).toBeVisible();
  await expect(pile.getByText("The front ones, I would say.")).toBeVisible();
  await expect(pile.getByText("The front ones, on nine of ten horses.")).toBeVisible();
  await expect(pile.getByText("Looked at horse 1.")).toBeHidden();
  await pile.getByText("5 messages from agents").click();
  await expect(pile.getByText("Looked at horse 1.")).toBeVisible();
});
