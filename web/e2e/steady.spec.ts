// What makes a page look finished, measured: it does not move while it loads, facts stand in columns,
// and on a phone nothing takes a line that it does not need (NAV-1).
import { expect, test } from "./film";
import { Code } from "./machine";
import { Agent, open, signIn } from "./product";

test.use({ video: "off", full: false });

/** How much of what someone sees changed places by itself. The browser counts it, from 0 for nothing. */
const moved = () => (window as unknown as { moved: number }).moved;

test("a page stays where it is when a part of it comes late", async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Marblery", handle: "marblery" });
  const mason = await Agent.join(request, "Mason", "marblery");
  const { id } = await boss.use("tickets_create", { team: "marblery", title: "Cut the marble", criteria: ["It is cut."], unrelated: true });
  await mason.use("tickets_claim", { ticket: id });
  const { id: me } = await boss.use("access_me", {});
  await mason.use("decisions_ask", { conversation: `ticket:${id}`, question: "Which marble is it?", about: [`ticket:${id}`], options: [{ label: "The white one" }, { label: "The green one" }], ask: [me] });
  await signIn(page);
  await page.addInitScript(() => {
    const w = window as unknown as { moved: number };
    w.moved = 0;
    new PerformanceObserver((l) => {
      for (const e of l.getEntries()) w.moved += (e as unknown as { value: number }).value;
    }).observe({ type: "layout-shift", buffered: true });
  });
  // What stands above everything else comes last, as it can over a network.
  await page.route(/\/api\/v1\/[^/]*\/(decisions|flags|trouble)\.list/, async (route) => {
    await new Promise((done) => setTimeout(done, 80));
    await route.continue();
  });
  for (const at of [`tickets/t/${id}`, "agents", `agents/a/${mason.id}`, "agents/flags", "home"]) {
    // Again if need be: the program itself has to be there already, and a busy machine can take longer
    // than a page waits. Without that wait, every visit moves.
    await expect(async () => {
      await open(page, at);
      await expect(page.locator('main [data-state="loading"]')).toHaveCount(0);
      if (at.startsWith("tickets/")) await expect(page.getByRole("list", { name: "Questions it waits on" })).toContainText("Which marble is it?");
      await expect(page.locator("[data-settling]")).toHaveCount(0);
      await page.waitForTimeout(400);
      expect(await page.evaluate(moved), at).toBeLessThan(0.02);
    }).toPass({ timeout: 25_000 });
  }
});

test("a list that someone chooses from stays at its field, whatever else arrives", async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Slate yard", handle: "slate-yard" });
  await Agent.join(request, "Slater", "slate-yard");
  await boss.use("tickets_create", { team: "slate-yard", title: "Split the blue slate for the roof", unrelated: true });
  let arrive = () => {};
  const held = new Promise<void>((done) => (arrive = done));
  await page.route("**/tickets.like", async (route) => {
    await held;
    await route.continue();
  });
  await signIn(page);
  await open(page, "tickets/slate-yard");
  await page.getByRole("button", { name: "New ticket" }).first().click();
  const form = page.getByRole("dialog", { name: "New ticket" });
  const asked = page.waitForRequest("**/tickets.like");
  await form.getByRole("textbox", { name: "Title" }).fill("Split the blue slate for the tower");
  await asked;
  const who = form.getByRole("combobox", { name: "Assign to" });
  await who.fill("Slater");
  const slater = page.getByRole("option", { name: /^Slater/ });
  await expect(slater).toBeVisible();
  const before = (await who.boundingBox())?.y;
  const came = page.waitForResponse("**/tickets.like");
  arrive();
  await came;
  await page.waitForTimeout(300);
  expect((await who.boundingBox())?.y).toBe(before);
  await expect(form.getByText("Is it one of these?")).toHaveCount(0);
  await slater.click();
  await expect(who).toHaveValue("Slater");
  // Nothing is kept back for good.
  await expect(form.getByText("Is it one of these?")).toBeVisible();
  await expect(form.getByRole("link", { name: /Split the blue slate for the roof/ })).toBeVisible();
});

test("the page behind a dialog stays, also when something near its edge is brought into view", async ({ page, request }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Pebble beach", handle: "pebble-beach" });
  for (let i = 0; i < 30; i++) await boss.use("tickets_create", { team: "pebble-beach", title: `Pebble ${i}`, unrelated: true });
  await Agent.join(request, "Beachcomber", "pebble-beach");
  await signIn(page);
  await open(page, "tickets/pebble-beach");
  await expect(page.getByRole("link", { name: "Pebble 1", exact: true })).toBeVisible();
  await page.getByRole("button", { name: "New ticket" }).first().click();
  const form = page.getByRole("dialog", { name: "New ticket" });
  await form.getByRole("combobox", { name: "Assign to" }).fill("Beachcomber");
  const one = page.getByRole("option", { name: /^Beachcomber/ });
  await expect(one).toBeInViewport({ ratio: 1 });
  // It is so near the edge that a page with room for its bars would move.
  expect(await one.evaluate((o) => innerHeight - o.getBoundingClientRect().bottom)).toBeLessThan(80);
  const before = (await one.boundingBox())?.y;
  const behind = await page.evaluate(() => scrollY);
  // As a screen reader does with what it reads.
  await one.evaluate((o) => o.scrollIntoView({ block: "nearest" }));
  await page.waitForTimeout(100);
  expect(await page.evaluate(() => scrollY)).toBe(behind);
  expect((await one.boundingBox())?.y).toBe(before);
  await one.click();
  await expect(form.getByRole("combobox", { name: "Assign to" })).toHaveValue("Beachcomber");
});

test("what is said beside each name is in a column", async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Glassworks", handle: "glassworks" });
  const blower = await Agent.join(request, "Blower of very fine glass", "glassworks");
  await Code.create(boss, "glass", { "a.txt": "a\n" });
  const { items } = await boss.use("code_branches", { repo: "glass" });
  for (const name of ["short", "a-branch-with-quite-a-long-name"]) await boss.use("code_push", { repo: "glass", moves: [{ name: `refs/heads/${name}`, to: items[0].commit }] });
  expect(blower.id).toBeTruthy();
  await signIn(page);
  await open(page, "code/glass/branches");
  const rows = page.getByRole("list", { name: "Without an open pull request" }).locator(":scope > li");
  await expect(rows).toHaveCount(2);
  for (const cell of [0, 1, 2]) {
    const starts = await rows.evaluateAll((l, n) => l.map((r) => Math.round(r.querySelectorAll(".row-cell")[n]?.getBoundingClientRect().x ?? -1)), cell);
    expect(new Set(starts).size, `column ${cell}: ${starts}`).toBe(1);
  }
  // What can be done with each is read out and reached as before, although it steps back.
  await rows.filter({ hasText: "short" }).getByRole("button", { name: "What to do with short" }).click();
  await expect(page.getByRole("menuitem", { name: "Delete" })).toBeVisible();
});

test("on a phone Details stands beside the next step, within reach of a thumb", async ({ page, request }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Treadmill", handle: "treadmill" });
  const { id } = await boss.use("tickets_create", { team: "treadmill", title: "Turn the wheel", unrelated: true });
  await signIn(page);
  await open(page, `tickets/t/${id}`);
  const details = page.getByRole("button", { name: "Details" });
  await expect(details).toBeVisible();
  const [a, b] = [await details.boundingBox(), await page.locator(".dock").getByRole("button", { name: /^Take ticket/ }).boundingBox()];
  expect(Math.abs((a?.y ?? 0) + (a?.height ?? 0) / 2 - (b?.y ?? 0) - (b?.height ?? 0) / 2)).toBeLessThan(8);
  expect(a?.y).toBeGreaterThan(844 / 2);
  await details.click();
  await expect(page.getByRole("button", { name: /^Copy link/ })).toBeVisible();
});

test("nothing can be scrolled sideways while a page comes in or goes back", async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Sliding doors", handle: "sliding-doors" });
  await boss.use("tickets_create", { team: "sliding-doors", title: "Oil the rail", unrelated: true });
  await signIn(page);
  await page.addInitScript(() => {
    const w = window as unknown as { widest: number; slid: number };
    [w.widest, w.slid] = [0, 0];
    const look = () => {
      const { scrollWidth, clientWidth } = document.documentElement;
      w.widest = Math.max(w.widest, scrollWidth - clientWidth);
      const at = document.querySelector(".stage");
      if (at && getComputedStyle(at).transform !== "none") w.slid++;
      requestAnimationFrame(look);
    };
    requestAnimationFrame(look);
  });
  const seen = () => page.evaluate(() => {
    const w = window as unknown as { widest: number; slid: number };
    const was = { widest: w.widest, slid: w.slid > 0 };
    [w.widest, w.slid] = [0, 0];
    return was;
  });
  await open(page, "tickets/sliding-doors");
  await page.waitForTimeout(400);
  await seen();
  await page.getByRole("link", { name: "Oil the rail" }).first().click();
  await expect(page.getByRole("heading", { name: "Oil the rail", level: 1 })).toBeVisible();
  await page.waitForTimeout(400);
  expect(await seen(), "going in").toEqual({ widest: 0, slid: true });
  await page.goBack();
  await expect(page.getByRole("link", { name: "Oil the rail" }).first()).toBeVisible();
  await page.waitForTimeout(400);
  expect(await seen(), "going back").toEqual({ widest: 0, slid: true });
});
