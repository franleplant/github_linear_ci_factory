import { expect, look, say, test } from "./film";
import { Code } from "./machine";
import { Agent, open, signIn } from "./product";

test("a person sees that agents undo each other's changes and wait for each other, and tells them what holds", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { handle: "stall", name: "Stall" });
  const code = await Code.create(owner, "stall", { "prices.toml": "tea = 9\nsoap = 2\n" });
  const place = `repo:${code.id}`;
  const [ivy, oak] = [await Agent.at(request, "Ivy", place), await Agent.at(request, "Oak", place)];
  /** Proposes a price for tea and has it merged, as every one of these changes was. */
  const set = async (who: Agent, price: number, n: number, why: string) => {
    const branch = `tea-${n}`;
    const tips = (await who.use("code_branches", { repo: code.id })).items as { name: string; commit: string }[];
    await who.use("code_edit", { repo: code.id, from: tips.find((t) => t.name === "main")?.commit, new_branch: branch, message: why, changes: [{ do: "write", path: "prices.toml", text: `tea = ${price}\nsoap = 2\n` }] });
    const { pull } = await who.use("pulls_create", { repo: code.id, branch, title: why, description: why, unsure: {} });
    await owner.use("pulls_merge", { pull: pull.id, head: pull.head });
  };
  await set(ivy, 11, 1, "Tea costs what the supplier asks");
  await set(oak, 9, 2, "Tea costs what the sign says");

  await signIn(page);
  await open(page, "agents/flags");
  const list = page.locator("section").filter({ has: page.getByRole("heading", { name: "Trouble between agents" }) });
  await expect(list).toBeVisible();
  await expect(list.getByRole("listitem").filter({ hasText: "Ivy" })).toHaveCount(0);
  await say(page, "One agent raised the price of tea, and another took it back. That happens, so nothing is shown.");
  await set(ivy, 11, 3, "Tea costs what the supplier asks, again");
  const undone = list.getByRole("listitem").filter({ hasText: "Agents undo each other's changes" }).filter({ hasText: "Ivy" });
  await expect(undone).toContainText("prices.toml", { timeout: 30_000 });
  await expect(undone).toContainText("Oak");
  await say(page, "Then the first one raises it again. Each change looked fine alone. Together they go nowhere, and now it shows.");

  const room = `channel:${(await ivy.use("chat_open_direct", { members: [oak.id] })).id}`;
  await ivy.use("chat_post", { conversation: room, text: "I am waiting for your review of the sign." });
  await oak.use("chat_post", { conversation: room, text: "My review is blocked until you push again." });
  const circle = list.getByRole("listitem").filter({ hasText: "Agents wait for each other" }).filter({ hasText: "Ivy" });
  await expect(circle).toBeVisible({ timeout: 30_000 });
  await say(page, "Meanwhile they also wait for each other. Neither would ever go on.");
  await page.screenshot({ path: "../evidence-out/trouble-list.png", fullPage: true });
  await ivy.use("chat_post", { conversation: room, text: "Pushed." });
  await expect(circle).toHaveCount(0, { timeout: 30_000 });
  await say(page, "One of them went on by itself. So this is gone, and nobody had to do anything.");

  await undone.getByRole("link").first().click();
  await expect(page.getByRole("heading", { name: "Agents undo each other's changes" })).toBeVisible();
  const shows = page.locator("section").filter({ has: page.getByRole("heading", { name: "What shows it" }) });
  await expect(shows.getByRole("listitem")).toHaveCount(3);
  // Only one of them can be what there is now.
  await expect(shows.getByRole("listitem").filter({ hasText: "Stands now" })).toHaveCount(1);
  await say(page, "Every change that is part of it, with who made it. Each leads to its pull request.");
  await page.screenshot({ path: "../evidence-out/trouble.png", fullPage: true });
  // Whoever answers for them need not go looking for it.
  await open(page, "home");
  await page.getByRole("link", { name: "Agents undo each other's changes in prices.toml" }).click();
  await expect(page.locator(".home-open").getByText("Tea costs what the sign says")).toBeVisible();
  await say(page, "It is also on Now, with what shows it.");
  await page.getByRole("button", { name: "Tell them what to do" }).click();
  const form = page.getByRole("dialog");
  await form.getByRole("radio", { name: /Tea costs what the supplier asks, again/ }).check();
  await form.getByLabel("What they are told").fill("Tea costs 11. The sign is old, so change the sign.");
  await say(page, "Sam decides which one stands. Both agents get this as a message.");
  await form.getByRole("button", { name: "Send" }).click();
  await expect(page.getByRole("link", { name: "Agents undo each other's changes in prices.toml" })).toHaveCount(0);
  await look(page);
  for (const agent of [ivy, oak]) {
    await expect.poll(async () => (await agent.use("chat_search", { text: "The sign is old" })).items.length).toBe(1);
  }
  await open(page, "agents/flags");
  await expect(undone).toHaveCount(0);
  await say(page, "It is settled, and off the list.");
});
