import { expect, look, say, test } from "./film";
import { Agent, open, signIn } from "./product";

test("a person puts many channels in order, and leaves several at once", { tag: "@film" }, async ({ page, request }) => {
  const sam = Agent.owner(request);
  await sam.use("access_create_team", { handle: "yard", name: "Yard" });
  const kim = await Agent.join(request, "Kim", "yard");
  const make = async (name: string, purpose: string) => (await sam.use("chat_create_channel", { name, purpose })).id as string;
  const garden = await make("garden-plans", "What we plant, and when");
  await make("garden-tools", "Who has the spade");
  await make("old-fence", "The fence that is gone");
  await make("old-shed", "The shed that is gone");
  await sam.use("chat_leave_channel", { channel: await make("garden-visits", "Who comes to see it") });
  await signIn(page);
  await open(page, "chat");
  const side = page.locator(".chat-side");
  const line = (name: string) => side.locator(".chat-line").filter({ hasText: name });
  const choose = async (name: string, what: string) => {
    await line(name).hover();
    await line(name).getByRole("button", { name: `Arrange ${name}` }).click();
    await page.getByRole("menuitem", { name: what, exact: true }).click();
  };
  await expect(line("garden-plans")).toBeVisible();
  await say(page, "Sam is in many channels. The ones that matter most can go to the top.");
  await choose("garden-plans", "Add to favorites");
  await expect(side.getByRole("navigation", { name: "Favorites" })).toContainText("garden-plans");
  await choose("garden-tools", "Move to a new section");
  const naming = page.getByRole("dialog", { name: "New section" });
  await naming.getByLabel("Name").fill("Garden");
  await naming.getByRole("button", { name: "Make section" }).click();
  const section = side.getByRole("navigation", { name: "Section Garden", exact: true });
  await expect(section).toContainText("garden-tools");
  await say(page, "Sections are Sam's own. Nobody else sees them.");
  await page.screenshot({ path: "../evidence-out/channels-side.png" });

  // A section that is closed still shows what is new in it.
  await section.getByRole("button", { name: "Garden", exact: true }).click();
  await expect(line("garden-tools")).toHaveCount(0);
  await kim.use("chat_join_channel", { channel: (await kim.use("chat_channels", { text: "garden-tools" })).items[0].id });
  await kim.use("chat_post", { conversation: `channel:${(await kim.use("chat_channels", { text: "garden-tools" })).items[0].id}`, text: "I have the spade." });
  await expect(line("garden-tools")).toBeVisible();
  await say(page, "A closed section still shows a channel with something new in it.");
  await section.getByRole("button", { name: "Garden", exact: true }).click();

  await side.getByRole("link", { name: "All channels" }).click();
  const main = page.getByRole("main");
  await main.getByRole("searchbox", { name: "Find a channel" }).fill("garden");
  const channels = main.getByRole("list", { name: "Channels" });
  await expect(channels.getByRole("listitem")).toHaveCount(3);
  await say(page, "All channels are found by name or by what they are for. Sam joins one more.");
  await page.screenshot({ path: "../evidence-out/channels-all.png" });
  await channels.getByRole("listitem").filter({ hasText: "garden-visits" }).getByRole("button", { name: "Join channel" }).click();
  await expect(line("garden-visits")).toBeVisible();

  await main.getByRole("link", { name: /^You are in/ }).click();
  await main.getByRole("searchbox", { name: "Find a channel" }).fill("old-");
  await channels.getByRole("checkbox", { name: "Choose old-fence" }).check();
  await channels.getByRole("checkbox", { name: "Choose old-shed" }).check();
  const bar = main.getByRole("region", { name: "Chosen channels" });
  await expect(bar).toContainText("2 chosen");
  await look(page);
  await say(page, "Several are muted, moved or left together.");
  await page.screenshot({ path: "../evidence-out/channels-several.png" });
  await bar.getByRole("button", { name: "Leave" }).click();
  await expect(bar).toBeHidden();
  await expect(line("old-fence")).toHaveCount(0);
  await expect(line("old-shed")).toHaveCount(0);
  const seen = await sam.use("chat_overview", {});
  expect(seen.channels.find((l: { channel: { id: string } }) => l.channel.id === garden).favorite).toBe(true);
});

test("channels not read for a month are offered for leaving, and staying is one press", async ({ page, request }) => {
  const sam = Agent.owner(request);
  const { id } = await sam.use("chat_create_channel", { name: "long-ago", purpose: "Nobody looks here" });
  // A month cannot pass here, so only this answer of the server is changed. When it says so is tested without a browser.
  await page.route("**/chat.overview", async (route) => {
    const response = await route.fetch();
    const body = await response.json();
    for (const l of body.output.channels) if (l.channel.id === id) l.unread_since = 1;
    await route.fulfill({ response, json: body });
  });
  await signIn(page);
  await open(page, "chat");
  await page.getByRole("link", { name: "1 channel you no longer read" }).click();
  const main = page.getByRole("main");
  await expect(main).toContainText("You have not read 1 of these for over a month");
  await page.screenshot({ path: "../evidence-out/channels-unread.png" });
  await main.getByRole("button", { name: "Choose them" }).click();
  await expect(main.getByRole("region", { name: "Chosen channels" })).toContainText("1 chosen");
  const kept = page.waitForRequest("**/chat.keep_channels");
  await main.getByRole("button", { name: "Stay in all of them" }).click();
  expect((await kept).postDataJSON()).toMatchObject({ channels: [id] });
});
