// The way of small things that people do all day: nothing moves under the hand, a name is taken as it
// was typed, and nobody loses the place they were at (NAV-2, NAV-7, NAV-8).
import { expect, test } from "./film";
import { Code } from "./machine";
import { Agent, goTo, open, signIn } from "./product";

test.use({ video: "off", full: false });

test("a ticket is made and given without leaving the page, and a file is opened by its name", async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Ferry crew", handle: "ferry-crew" });
  await boss.use("access_create_team", { name: "Ferry shore", handle: "ferry-shore" });
  const mate = await Agent.join(request, "Ferry mate 2", "ferry-crew");
  await Agent.join(request, "Ferry mate 21", "ferry-crew");
  await Code.create(boss, "ferry-deck", { "deck/timetable.ts": "export const first = 6;\n" });
  await signIn(page);
  await open(page, "agents/rules");
  await expect(page.getByRole("button", { name: "New rule" })).toBeVisible();

  // One letter, the title, the name, and it is made. The page behind it is still the same.
  await page.keyboard.press("c");
  const form = page.getByRole("dialog", { name: "New ticket" });
  await form.getByLabel("Team").selectOption({ label: "Ferry crew" });
  await form.getByLabel("Title").fill("Count the lifebelts");
  await form.getByRole("combobox", { name: "Assign to" }).pressSequentially("Ferry mate 2");
  await expect(page.getByRole("option", { name: "Ferry mate 2", exact: true }).or(page.getByRole("option", { name: "Ferry mate 2 Agent" }))).toBeVisible();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("listbox")).toHaveCount(0);
  await page.keyboard.press("Control+Enter");
  await expect(form).toHaveCount(0);
  await expect(page).toHaveURL(/agents\/rules$/);
  const made = page.getByRole("status", { name: "Messages" });
  await expect(made).toContainText("Made: Count the lifebelts");
  await made.getByRole("link", { name: "Open" }).click();
  await expect(page.getByRole("heading", { name: "Count the lifebelts", level: 1 })).toBeVisible();
  const { items } = await boss.use("tickets_list", { team: "ferry-crew" });
  expect(items.map((x: { title: string; assignee: string }) => [x.title, x.assignee])).toEqual([["Count the lifebelts", mate.id]]);

  // A file by its name, from any page, and in the search of everything. Code is searched a moment after it came.
  await expect(async () => {
    await page.keyboard.press("Escape");
    await page.keyboard.press("Control+k");
    await page.getByRole("combobox", { name: "Find, do or ask" }).fill("timetable.ts");
    await expect(page.getByRole("option", { name: /deck\/timetable\.ts/ })).toBeVisible({ timeout: 2000 });
  }).toPass({ timeout: 30_000 });
  await page.getByRole("option", { name: /deck\/timetable\.ts/ }).click();
  await expect(page).toHaveURL(/code\/ferry-deck\/files\/deck\/timetable\.ts$/);
  await open(page, "search?q=timetable.ts");
  await expect(page.getByRole("list", { name: "Found in code" })).toContainText("ferry-deck/deck/timetable.ts");
});

test("a name that arrives after it was typed is chosen all the same", async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Ferry late", handle: "ferry-late" });
  const longer = await Agent.join(request, "Late mate 21", "ferry-late");
  let arrive = () => {};
  const held = new Promise<void>((done) => (arrive = done));
  await page.route("**/access.members", async (route) => {
    await held;
    await route.continue();
  });
  await signIn(page);
  await open(page, "tickets/ferry-late");
  await page.getByRole("button", { name: "New ticket" }).first().click();
  const form = page.getByRole("dialog", { name: "New ticket" });
  await form.getByLabel("Title").fill("Coil the late rope");
  const who = form.getByRole("combobox", { name: "Assign to" });
  await who.pressSequentially("Late mate 2");
  await expect(page.getByRole("option", { name: /^Late mate/ })).toHaveCount(0);

  // The first names come, and the only one that fits is marked.
  arrive();
  const marked = (name: string) => expect(who).toHaveAttribute("aria-activedescendant", new RegExp(`${name}$`));
  await marked(longer.id);
  // The one that was typed joins only now. It is marked instead, and Enter takes it.
  const mate = await Agent.join(request, "Late mate 2", "ferry-late");
  await marked(mate.id);
  await page.keyboard.press("Enter");
  await expect(page.getByRole("listbox")).toHaveCount(0);
  await expect(who).toHaveValue("Late mate 2");
  await page.keyboard.press("Control+Enter");
  await expect(form).toHaveCount(0);
  const { items } = await boss.use("tickets_list", { team: "ferry-late" });
  expect(items.map((x: { title: string; assignee: string }) => [x.title, x.assignee])).toEqual([["Coil the late rope", mate.id]]);
});

test("whoever goes back is where they were in the list, and goes on from there", async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Pier", handle: "pier" });
  for (let i = 10; i < 50; i++) await boss.use("tickets_create", { team: "pier", title: `Plank ${i}`, unrelated: true });
  await signIn(page);
  await open(page, "tickets/pier");
  const plank = (n: number) => page.getByRole("link", { name: `Plank ${n}`, exact: true });
  await expect(plank(10)).toBeVisible();
  const at = () => page.evaluate(() => document.activeElement?.textContent);
  for (let i = 0; i < 30; i++) await page.keyboard.press("j");
  const here = await at();
  const top = await page.evaluate(() => scrollY);
  expect(top).toBeGreaterThan(200);
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { name: here ?? "", level: 1 })).toBeVisible();
  await page.goBack();
  await expect.poll(at).toBe(here);
  expect(Math.abs((await page.evaluate(() => scrollY)) - top)).toBeLessThan(5);
  await page.keyboard.press("j");
  expect(await at()).not.toBe(here);
  // Going to a page anew begins at its top.
  await goTo(page, "Pull requests");
  await expect(page.getByRole("heading", { name: "Pull requests", level: 1 })).toBeFocused();
});

test("on a phone what can be done with a list stands on one line within reach of a thumb", async ({ page, request }) => {
  // Also with a long name, which is cut.
  await Agent.owner(request).use("access_create_team", { name: "Lighthouse and harbour keepers", handle: "keepers" });
  await page.setViewportSize({ width: 390, height: 844 });
  await signIn(page);
  await open(page, "tickets/keepers");
  await expect(page.getByRole("heading", { name: "Tickets", level: 1 })).toBeInViewport();
  const team = page.getByRole("button", { name: "Lighthouse and harbour keepers" });
  await expect(team).toBeVisible();
  const make = page.getByRole("button", { name: "New ticket" });
  await expect(make).toBeVisible();
  const [a, b] = [await team.boundingBox(), await make.boundingBox()];
  expect(Math.abs((a?.y ?? 0) + (a?.height ?? 0) / 2 - (b?.y ?? 0) - (b?.height ?? 0) / 2)).toBeLessThan(8);
  expect(b?.y).toBeGreaterThan(844 / 2);
  expect((b?.x ?? 0) + (b?.width ?? 0)).toBeLessThanOrEqual(390);
  await make.click();
  await expect(page.getByRole("dialog", { name: "New ticket" }).getByLabel("Title")).toBeFocused();
});
