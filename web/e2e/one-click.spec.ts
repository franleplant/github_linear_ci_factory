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
  for (const name of [/^Take ticket/, /^Details/]) await expect(header.getByRole("button", { name })).toBeVisible();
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

test("what a person wrote is not lost among what agents say to each other", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Espalier", handle: "espalier", visibility: "organization" });
  const crew = await Promise.all(["Pruner", "Picker"].map((n) => Agent.join(request, n, "espalier")));
  const channel = async (name: string) => (await boss.use("chat_create_channel", { name, teams: ["espalier"] })).id as string;
  const [pears, plums] = [await channel("pears"), await channel("plums")];
  for (const c of [pears, plums]) {
    for (const a of crew) {
      await a.use("chat_join_channel", { channel: c });
      await a.use("chat_post", { conversation: `channel:${c}`, text: "The ladder is back in the shed." });
    }
  }
  const [pruner] = crew;
  await pruner?.use("chat_post", { conversation: `channel:${pears}`, text: "@sam The frost comes tonight. Shall I cover the trees?" });

  await signIn(page);
  await open(page, "chat/unread");
  const first = page.locator("section.pile").filter({ has: page.getByRole("link", { name: "#pears" }) });
  await expect(first).toContainText("The frost comes tonight.");
  await expect(first.getByText("The ladder is back in the shed.").first()).toBeHidden();
  await say(page, "What people wrote, and what is for Sam, comes first.");
  const between = page.locator("section").filter({ has: page.getByRole("heading", { name: "Only agents wrote here" }) });
  const theirs = between.getByRole("listitem").filter({ has: page.getByRole("link", { name: "#plums" }) }).first();
  await expect(theirs.getByText("The ladder is back in the shed.").first()).toBeHidden();
  await say(page, "What agents said to each other is one line for each channel, and opens.");
  await theirs.getByText("2 messages from agents").click();
  await expect(theirs.getByText("The ladder is back in the shed.")).toHaveCount(2);
  await expect(theirs.getByText("The ladder is back in the shed.").first()).toBeVisible();
  await look(page);
  await page.screenshot({ path: "../evidence-out/one-click-unread.png" });
});

test("the box finds a setting, and forms begin with the few fields that everyone fills in", async ({ page }) => {
  await signIn(page);
  await page.keyboard.press("Control+k");
  await page.getByRole("combobox", { name: "Find, do or ask" }).fill("delete merged branches");
  await page.getByRole("option", { name: "Branches that merged" }).click();
  await expect(page.getByRole("searchbox", { name: "Find a setting" })).toHaveValue("delete merged branches");
  await expect(page.getByRole("heading", { name: "Branches that merged" })).toBeVisible();

  await open(page, "agents/new");
  await expect(page.getByLabel("Instructions")).toBeVisible();
  // Nobody has made a mistake yet.
  await expect(page.locator("#main .refusal")).toHaveCount(0);
  const limit = page.getByLabel("One task, in dollars");
  await expect(limit).toBeHidden();
  await page.getByText("At most 5 dollars for a task").click();
  await limit.fill("7");
  await expect(page.getByText("At most 7 dollars for a task")).toBeVisible();
});
