import { expect, look, say, test } from "./film";
import { Agent, open, signIn } from "./product";

test.use({ full: false });

test("a page shows what someone came for, and keeps the rest one click away", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Kiln", handle: "kiln", visibility: "organization" });
  const glaze = (await boss.use("tickets_create", { team: "kiln", title: "Glaze the blue bowls", description: "Twelve bowls, two coats.", priority: 2 })).id as string;
  const mix = (await boss.use("tickets_create", { team: "kiln", title: "Mix the blue glaze", priority: 0 })).id as string;

  await signIn(page);
  await open(page, `tickets/t/${glaze}`);
  await say(page, "A ticket shows what it is, where it stands, and one next step.");
  const header = page.locator(".object > header");
  for (const name of [/^Claim/, /^Details/]) await expect(header.getByRole("button", { name })).toBeVisible();
  await expect(header.getByRole("button")).toHaveCount(2);
  const details = page.getByRole("complementary", { name: "Details" });
  await expect(details).toBeHidden();
  await expect(page.getByRole("button", { name: "Edit", exact: true })).toBeHidden();
  await look(page);
  await page.screenshot({ path: "../evidence-out/one-click-ticket.png" });

  await say(page, "Everything else is behind Details, also from the keyboard with a full stop.");
  await header.getByRole("button", { name: "Details" }).click();
  await expect(details.getByRole("button", { name: "Edit", exact: true })).toBeVisible();
  await expect(details.getByRole("button", { name: "Copy link" })).toBeVisible();
  await look(page);
  await page.screenshot({ path: "../evidence-out/one-click-ticket-details.png" });

  await say(page, "They stay open on the next page, until someone closes them.");
  await open(page, `tickets/t/${mix}`);
  await expect(details).toBeVisible();
  await page.keyboard.press(".");
  await expect(details).toBeHidden();
  await expect(header.getByRole("button", { name: "Details" })).toHaveAttribute("aria-expanded", "false");

  await say(page, "The key of an action works while its button is out of sight.");
  await page.keyboard.press("e");
  await expect(page.getByRole("dialog", { name: "Edit", exact: true })).toBeVisible();
  await page.keyboard.press("Escape");

  await say(page, "In the list, only what makes someone act stands beside a title.");
  await open(page, "tickets/kiln");
  const list = page.getByRole("list", { name: "Tickets" }).first();
  await expect(list.getByRole("listitem").filter({ hasText: "Mix the blue glaze" }).getByRole("img", { name: "Urgent" })).toBeVisible();
  await expect(list.getByRole("img", { name: "Normal" })).toHaveCount(0);
  await expect(list.locator("time")).toHaveCount(0);
  await expect(page.getByRole("link", { name: "Closed", exact: true })).toHaveCount(0);
  await look(page);
  await page.screenshot({ path: "../evidence-out/one-click-list.png" });
});

test("what holds work up is never behind a click", async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Loom", handle: "loom", visibility: "organization" });
  const warp = (await boss.use("tickets_create", { team: "loom", title: "Warp the loom" })).id as string;
  const weave = (await boss.use("tickets_create", { team: "loom", title: "Weave the red cloth" })).id as string;
  await boss.use("tickets_link", { ticket: weave, kind: "blocked_by", other: warp });
  await signIn(page);
  await open(page, `tickets/t/${weave}`);
  await expect(page.getByRole("complementary", { name: "Details" })).toBeHidden();
  await expect(page.locator(".main")).toContainText("Warp the loom");
});

test("whoever wants it has all of it open from the start", async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Forge", handle: "forge", visibility: "organization" });
  const nail = (await boss.use("tickets_create", { team: "forge", title: "Forge forty nails" })).id as string;
  await signIn(page);
  await page.getByRole("button", { name: /Sam/ }).last().click();
  await page.getByRole("menuitem", { name: "Appearance and language" }).click();
  await page.getByLabel("Show everything right away").check();
  await page.keyboard.press("Escape");
  await open(page, `tickets/t/${nail}`);
  await expect(page.getByRole("button", { name: "Edit", exact: true })).toBeVisible();
  await open(page, "tickets/forge");
  await expect(page.getByRole("link", { name: "Closed", exact: true })).toBeVisible();
});
