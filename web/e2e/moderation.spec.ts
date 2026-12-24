// Holding back abuse on what is public (ADM-13).
import { expect, say, test } from "./film";
import { Agent, open, signIn } from "./product";
import { member } from "./person";

test("something reported is hidden, and whoever wrote it is blocked", { tag: "@film" }, async ({ page, request, browser }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Jetty", handle: "jetty" });
  const { id: channel } = await boss.use("chat_create_channel", { name: "jetty-talk" });
  const eve = await member(browser, "Eve Loud");
  const rita = await member(browser, "Rita Calm");
  const hers = await browser.newContext({ baseURL: process.env.E2E_URL ?? "" });
  await hers.addCookies(eve.cookies);
  const post = (text: string) => hers.request.post(`/api/v1/${process.env.E2E_ORG ?? "acme"}/chat.post`, { data: { conversation: `channel:${channel}`, text } });
  const joins = await hers.request.post(`/api/v1/${process.env.E2E_ORG ?? "acme"}/chat.join_channel`, { data: { channel } });
  expect(joins.ok(), await joins.text()).toBe(true);
  const sold = await post("Cheap anchors, only today, at my shop");
  expect(sold.ok(), await sold.text()).toBe(true);

  // Rita reports it.
  const second = await browser.newContext({ baseURL: process.env.E2E_URL ?? "" });
  await second.addCookies(rita.cookies);
  const said = await second.request.post(`/api/v1/${process.env.E2E_ORG ?? "acme"}/chat.read`, { data: { conversation: `channel:${channel}` } });
  const message = /"id":"([^"]+)"[^{}]*?/.exec(JSON.stringify((await said.json()).output.items ?? (await said.json()).output.messages))?.[1] ?? "";
  const report = await second.request.post(`/api/v1/${process.env.E2E_ORG ?? "acme"}/moderation.report`, { data: { on: `message:${message}`, why: "spam", text: "This is an advertisement." } });
  expect(report.ok(), await report.text()).toBe(true);

  await signIn(page, "moderation");
  const reports = page.getByRole("list", { name: "Reports" });
  await expect(reports).toContainText("This is an advertisement.");
  await say(page, "Anyone can report what should not be there. It comes to those who manage the place.");
  await open(page, `chat/c/${channel}`);
  const row = page.locator("article.message").filter({ hasText: "Cheap anchors" });
  await row.hover();
  await row.getByRole("button", { name: "More for this message" }).click();
  await page.getByRole("menuitem", { name: "Hide" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Hide" }).click();
  await expect(page.getByText("Hidden by someone who manages this place: Spam.")).toBeVisible();
  await say(page, "Hidden: only whoever wrote it and those who manage the place still read it.");

  await open(page, "moderation");
  await reports.getByRole("button", { name: "I did something about it" }).first().click();
  await expect(page.getByText("Nothing was reported")).toBeVisible();
  await page.getByRole("button", { name: "Block", exact: true }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("combobox", { name: "Name" }).fill("Eve");
  await page.getByRole("option", { name: "Eve Loud" }).click();
  await dialog.getByLabel("Why").fill("Advertises again and again");
  await dialog.getByRole("button", { name: "Block" }).click();
  await expect(page.getByRole("list", { name: "Blocked" })).toContainText("Eve Loud");
  await say(page, "Blocked for a week: she can read, and not write.");
  expect((await post("More anchors")).ok()).toBe(false);
  await page.getByRole("list", { name: "Blocked" }).getByRole("button", { name: "Unblock" }).click();
  await expect(page.getByText("Nobody.")).toBeVisible();
});
