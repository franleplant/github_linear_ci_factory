import { expect, look, say, test } from "./film";
import { Agent, open, signIn } from "./product";

test("chosen numbers are on one page, and on a wall screen", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Beacon", handle: "beacon" });
  const make = async (title: string): Promise<string> => (await boss.use("tickets_create", { team: "beacon", title, unrelated: true })).id;
  const [lamp] = [await make("Replace the lamp"), await make("Paint the railing"), await make("Count the ships")];
  const done = await make("Sweep the stairs");
  await boss.use("tickets_finish", { ticket: done, anyway: "It is clean" });
  const act = "{ op = 'tickets.list', input = { team = 'beacon' } }";
  const flow = await boss.use("workflows_save", { place: "team:beacon", text: `name = 'Look out'\non = [{ by_hand = true }]\n[[steps]]\nid = 'a'\nact = ${act}\n` });
  await boss.use("workflows_turn_on", { workflow: flow.id });
  await boss.use("workflows_start", { workflow: flow.id });

  await signIn(page);
  await open(page, "plans/dashboards");
  await say(page, "Sam wants the numbers that matter to one team on one page.");
  await page.getByRole("button", { name: "New dashboard" }).click();
  const made = page.getByRole("dialog", { name: "New dashboard" });
  await made.getByLabel("Name").fill("The lighthouse today");
  await made.getByLabel("Who sees it").selectOption("Beacon");
  await made.getByRole("button", { name: "Create dashboard" }).click();
  await expect(page.getByRole("heading", { name: "The lighthouse today", level: 1 })).toBeVisible();

  const add = async (what: string, about: string, more: (form: ReturnType<typeof page.getByRole>) => Promise<unknown> = async () => undefined) => {
    await page.getByRole("button", { name: "Add a tile" }).click();
    const form = page.getByRole("dialog", { name: "Add a tile" });
    await form.getByLabel("What it shows").selectOption(what);
    await form.getByLabel("Of what").selectOption(about);
    await more(form);
    await form.getByRole("button", { name: "Add", exact: true }).click();
    await expect(form).toHaveCount(0);
  };
  await add("Tickets", "Beacon", (form) => form.getByLabel("Title").fill("Open work"));
  const work = page.getByRole("region", { name: "Open work" });
  await expect(work.locator(".tile-number")).toHaveText("3");
  await expect(work.getByRole("link", { name: /Replace the lamp/ })).toBeVisible();
  await expect(work.getByText("Not started").first()).toBeVisible();
  await say(page, "A tile is a number with the first of what is behind it.");
  // Left without a title, tiles about tickets still say which.
  await add("Tickets", "Beacon", (form) => form.getByLabel("Which tickets").selectOption("Urgent"));
  await expect(page.getByRole("region", { name: "Urgent tickets: Beacon" })).toContainText("None at the moment.");
  await add("Tickets finished by week", "Beacon");
  await add("Runs by day", "Beacon");
  await add("Merge queues", "Everything you can see");
  const runs = page.getByRole("region", { name: "Runs by day: Beacon" });
  await expect(runs.locator(".tile-number")).toContainText("1");
  await say(page, "Finished work, runs and merge queues are beside it, each by day or by week.");
  await page.screenshot({ path: "../evidence-out/dashboard.png", fullPage: true });
  await look(page);
  await page.getByRole("button", { name: "Change Runs by day: Beacon" }).click();
  await page.getByRole("menuitem", { name: "Move forward" }).click();
  await expect(page.locator(".tile h2").nth(2)).toHaveText("Runs by day: Beacon");

  await page.getByRole("link", { name: "Wall screen" }).click();
  await say(page, "On a wall screen it is large enough to read from across the room.");
  // Nobody scrolls a wall.
  await expect.poll(() => page.locator(".wall").evaluate((x) => x.scrollHeight <= x.clientHeight)).toBe(true);
  await boss.use("tickets_claim", { ticket: lamp });
  await boss.use("tickets_finish", { ticket: lamp, anyway: "It shines" });
  await expect(page.getByRole("region", { name: "Open work" }).locator(".tile-number")).toHaveText("2");
  await say(page, "Someone finished a ticket, and the number changed by itself.");
  await page.screenshot({ path: "../evidence-out/dashboard-wall.png" });
  await page.keyboard.press("Escape");
  await page.getByRole("link", { name: "Open work" }).click();
  await expect(page.getByRole("link", { name: /Paint the railing/ })).toBeVisible();
  await expect(page.getByRole("link", { name: /Replace the lamp/ })).toHaveCount(0);
  await say(page, "Every number opens what is behind it.");
});
