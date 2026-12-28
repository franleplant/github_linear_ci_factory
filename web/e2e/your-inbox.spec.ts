import { expect, look, say, test } from "./film";
import { member } from "./person";
import { Agent, open, org, signIn } from "./product";

test.beforeAll(async ({ request }) => {
  // After a failure this starts again, and the team is there already.
  await Agent.owner(request).use("access_create_team", { name: "Shop floor", handle: "floor", visibility: "organization" }).catch(() => undefined);
});

test("what needs someone reaches them once, says why, and leaves when it is dealt with", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  const me = (await boss.use("access_me", {})).id;
  // What the scripts before this one left.
  const old = await boss.use("inbox_list", {});
  await boss.use("inbox_clear", { seen: old.seen });
  const agent = await Agent.join(request, "Scout", "floor");
  const ask = async (title: string) => (await agent.use("tickets_create", { team: "floor", title, assignee: me })).id as string;

  await signIn(page);
  await page.getByRole("main").getByRole("link", { name: "Notifications" }).click();
  await expect(page.getByRole("heading", { name: "Notifications", exact: true })).toBeVisible();
  await expect(page.getByText("Nothing needs you")).toBeVisible();
  await say(page, "This is the inbox. Nothing needs Sam right now.");

  await say(page, "An agent finds three problems and assigns them to Sam.");
  const price = await ask("The price is wrong on the receipt");
  const door = await ask("The side door does not lock");
  const lamp = await ask("The lamp over the till flickers");
  const row = (title: string) => page.getByRole("listitem").filter({ hasText: title });
  await expect(row("The price is wrong")).toContainText("This ticket was assigned to you.");
  await expect(row("The price is wrong")).toContainText("Scout");
  await expect(row("The price is wrong")).toContainText("Waits for you");
  await expect(row("The lamp over")).toContainText("Waits for you");
  await say(page, "Each arrives at once, and says what happened, who did it, and why Sam was told.");
  await page.screenshot({ path: "../evidence-out/inbox.png" });

  await say(page, "Everything answers to the keyboard. J moves down, and D clears.");
  await page.keyboard.press("j");
  await expect(row("The lamp over").getByRole("link", { name: /lamp/ })).toBeFocused();
  await page.keyboard.press("d");
  await expect(row("The lamp over")).toHaveCount(0);
  await expect(row("The side door").getByRole("link", { name: /side door/ })).toBeFocused();
  await say(page, "The next one is ready. L puts it off for later, here until tomorrow.");
  await page.keyboard.press("l");
  await page.getByRole("button", { name: /Tomorrow morning/ }).click();
  await expect(row("The side door")).toHaveCount(0);

  const now = page.getByRole("navigation", { name: "Main screens" }).filter({ visible: true }).getByRole("link", { name: "Inbox" });
  const inbox = page.getByRole("main").getByRole("link", { name: "Notifications" });
  await now.click();
  await expect(inbox.locator(".badge")).toHaveText("1");
  await say(page, "Beside the inbox stands how many things are left in it.");
  await inbox.click();

  await say(page, "Sam starts to work on the last one, on its own page.");
  await page.getByRole("link", { name: "The price is wrong on the receipt" }).click();
  await page.getByRole("button", { name: /^Take ticket/ }).first().click();
  await say(page, "The inbox noticed. What is dealt with elsewhere leaves by itself.");
  await now.click();
  await inbox.click();
  await expect(page.getByText("Nothing needs you")).toBeVisible();

  await page.getByRole("link", { name: "Done", exact: true }).click();
  await expect(row("The price is wrong")).toContainText("Dealt with elsewhere");
  await row("The lamp over").getByRole("button", { name: /Bring back/ }).click();
  await expect(row("The lamp over")).toHaveCount(0);
  await say(page, "What was cleared can be brought back for 90 days.");
  await page.getByRole("link", { name: "Put off", exact: true }).click();
  await expect(row("The side door")).toContainText("Back");
  await page.getByRole("navigation", { name: "Kinds of notifications" }).getByRole("link", { name: /^Open/ }).click();
  await expect(row("The lamp over")).toBeVisible();

  await say(page, "Several things about one ticket are one item.");
  await agent.use("tickets_cancel", { ticket: lamp, reason: "It was the bulb." });
  await agent.use("tickets_reopen", { ticket: lamp });
  await look(page);
  await boss.use("inbox_choose", { routes: [{ kind: "news", source: "agent", routes: { app: true, browser: false, email: false, summary: false } }] });
  await agent.use("tickets_cancel", { ticket: lamp, reason: "Sold the lamp." });
  await agent.use("tickets_reopen", { ticket: lamp });
  await agent.use("tickets_update", { ticket: lamp, assignee: null });
  await agent.use("tickets_update", { ticket: lamp, assignee: me });
  await expect(row("The lamp over")).toContainText("This ticket was opened again.");
  await expect(row("The lamp over")).toContainText("This ticket was assigned to you.");
  await look(page);
  await page.screenshot({ path: "../evidence-out/inbox-one-item.png" });
  await boss.use("inbox_choose", { reset: true });
  expect(price && door).toBeTruthy();
});

test("someone chooses what they follow, and by which way each thing reaches them", { tag: "@film" }, async ({ page, request }) => {
  const agent = await Agent.join(request, "Finch", "floor");
  const id = (await agent.use("tickets_create", { team: "floor", title: "Order more paper" })).id as string;
  await signIn(page);
  await open(page, `tickets/t/${id}`);
  await expect(page.getByRole("heading", { name: "Order more paper" })).toBeVisible();
  const state = page.getByRole("button", { name: /^(Follow|Following|Muted)$/ });
  await expect(state).toHaveText("Follow");
  await say(page, "Sam did not make this ticket, so Sam hears nothing of it. F follows it.");
  await page.keyboard.press("f");
  await expect(state).toHaveText("Following");
  await say(page, "M mutes it. Then only what is meant for Sam still arrives, such as a request.");
  await page.keyboard.press("m");
  await expect(state).toHaveText("Muted");

  await open(page, "inbox/following");
  const row = page.getByRole("listitem").filter({ hasText: "Order more paper" });
  await expect(row).toContainText("You chose this");
  await say(page, "Everything followed or muted is in one place, and can be changed there.");
  await row.getByRole("button", { name: /Muted/ }).click();
  await page.getByRole("menuitem", { name: /Do not follow/ }).click();
  await expect(row).toContainText("Not following");
  await page.screenshot({ path: "../evidence-out/inbox-following.png" });

  await page.getByRole("link", { name: "What reaches you" }).click();
  const box = page.getByRole("checkbox", { name: "Requests, From agents: Email" });
  await expect(box).not.toBeChecked();
  await say(page, "Here Sam chooses the way for each kind of thing and whoever caused it. People and decisions come first.");
  await box.check();
  await expect(box).toBeEnabled();
  await page.reload();
  await expect(box).toBeChecked();
  await say(page, "Requests from agents now arrive by email too.");
  await page.screenshot({ path: "../evidence-out/inbox-settings.png", fullPage: true });
  await page.getByLabel("Sent at").selectOption("7");
  await expect(page.getByLabel("Sent at")).toHaveValue("7");
  await page.getByRole("button", { name: "Set these back to how they began" }).click();
  await expect(box).not.toBeChecked();
});

test("the browser shows what someone chose to see there, unless they are looking at Plumbline", async ({ page, request, context }) => {
  await context.grantPermissions(["notifications"]);
  // The engine shows them where a script cannot see, so what the page asks for is kept instead.
  await page.addInitScript(() => {
    const kept: unknown[] = [];
    class Kept {
      static permission = "granted";
      static requestPermission = () => Promise.resolve("granted");
      onclick: (() => void) | null = null;
      constructor(title: string, options: { body: string; tag: string }) {
        kept.push({ title, body: options.body, click: () => this.onclick?.() });
      }
      close() {}
    }
    Object.assign(window, { Notification: Kept, kept });
    document.hasFocus = () => (window as { looking?: boolean }).looking === true;
  });
  const boss = Agent.owner(request);
  const me = (await boss.use("access_me", {})).id;
  const agent = await Agent.join(request, "Wren", "floor");
  const heard = page.waitForResponse((r) => r.url().endsWith("/inbox.arrived") && r.request().postData() !== '{"after":null}');
  await signIn(page);
  await heard;
  const kept = () => page.evaluate(() => (window as unknown as { kept: { title: string; body: string }[] }).kept.map(({ title, body }) => ({ title, body })));
  await agent.use("tickets_create", { team: "floor", title: "Water the plants", assignee: me });
  await expect.poll(kept).toEqual([{ title: "Water the plants", body: "Wren (agent): This ticket was assigned to you." }]);
  await page.evaluate(() => (window as unknown as { kept: { click: () => void }[] }).kept[0]?.click());
  await expect(page.getByRole("heading", { name: "Water the plants" })).toBeVisible();

  await page.evaluate(() => Object.assign(window, { looking: true }));
  await agent.use("tickets_create", { team: "floor", title: "Feed the cat", assignee: me });
  await page.waitForTimeout(1500);
  expect(await kept()).toHaveLength(1);
});

test("what happened alike to many is one row, and is cleared as one", async ({ page, request, browser }) => {
  const boss = Agent.owner(request);
  const { id, cookies } = await member(browser, "Ines Alma");
  for (const n of [1, 2, 3, 4]) {
    const agent = await Agent.join(request, `Shelf counter ${n}`, "floor");
    await boss.use("access_set_sponsor", { agent: agent.id, sponsor: { member: id } });
  }
  await page.context().addCookies(cookies);
  await page.goto(`/${org}/inbox`);
  const rows = page.getByRole("list", { name: "Notifications" }).locator(".inbox-item");
  const theirs = rows.filter({ hasText: "You answer for this agent now." });
  await expect(theirs).toHaveCount(1);
  await expect(theirs).toContainText("Shelf counter 4");
  // The number beside it says how many things there are, and not how many agents.
  await expect(page.getByRole("navigation", { name: "Kinds of notifications" }).getByRole("link", { name: /^Open/ })).toContainText("1");
  await theirs.getByRole("button", { name: "3 more like this" }).click();
  for (const n of [1, 2, 3]) await expect(theirs.getByRole("link", { name: `Shelf counter ${n}` })).toBeVisible();
  await page.screenshot({ path: "../evidence-out/inbox-alike.png" });
  await theirs.getByRole("button", { name: /^Clear/ }).click();
  await expect(theirs).toHaveCount(0);
  await page.getByRole("button", { name: "Undo" }).click();
  await expect(theirs.getByRole("button", { name: "3 more like this" })).toBeVisible();
});
