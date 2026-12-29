import { expect, test } from "./film";
import { Agent, open, signIn } from "./product";

test.use({ video: "off", full: false });

test("one goal is put first, agents take its tickets next, and that is taken back", async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Glazery", handle: "glazery", visibility: "organization" });
  const kiln = await Agent.join(request, "Kiln keeper", "glazery");
  const goal = async (name: string) => (await boss.use("projects_create", { name, teams: ["glazery"], state: "active" })).id as string;
  const [bowls, tiles] = [await goal("Bowls for spring"), await goal("Tiles for the station")];
  const add = async (title: string, priority: number, project?: string) => (await boss.use("tickets_create", { team: "glazery", title, priority, unrelated: true, ...(project ? { project } : {}) })).id as string;
  await add("Shape the bowls", 1, bowls);
  const cut = await add("Cut the tiles", 2, tiles);
  await add("Pack the tiles", 4, tiles);
  const saw = await add("Sharpen the saw", 3);
  await boss.use("tickets_link", { ticket: cut, kind: "blocked_by", other: saw });

  await signIn(page);
  await open(page, `plans/p/${tiles}`);
  await page.getByRole("button", { name: "Put first" }).click();
  const dialog = page.getByRole("dialog", { name: "Put first" });
  await expect(dialog).toContainText("Agents take its 1 open ticket next. 1 agent holds no ticket now.");
  await expect(dialog.getByRole("region", { name: "Goes first too" })).toContainText("Sharpen the saw");
  await expect(dialog.getByRole("region", { name: "Waits longer" })).toContainText("Bowls for spring");
  await dialog.getByLabel("For how long").selectOption({ label: "For a week" });
  await dialog.getByLabel("Why").fill("The station opens early.");
  await dialog.getByRole("button", { name: "Put first" }).click();
  const first = page.locator(".is-first");
  await expect(first).toContainText("The station opens early.");
  await expect(page.getByRole("button", { name: "Put first" })).toHaveCount(0);

  const took = await kiln.use("tickets_claim_next", { team: "glazery" });
  expect([took.ticket.title, took.because]).toEqual(["Sharpen the saw", 'This holds up "Tiles for the station", which goes first now: The station opens early.']);
  // The other goal is not called stuck or not begun, and its line says what comes before it.
  await open(page, "plans");
  const row = page.locator(".project-rows > li").filter({ has: page.getByRole("link", { name: "Bowls for spring" }) });
  await expect(row).toContainText("After Tiles for the station");
  await expect(row).toContainText("Comes later");
  await open(page, `plans/p/${bowls}`);
  await expect(page.getByText("another goal goes first")).toBeVisible();
  await page.getByRole("link", { name: "Tiles for the station" }).first().click();

  await page.setViewportSize({ width: 320, height: 700 });
  await expect(first).toBeVisible();
  await expect.poll(() => page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320);
  await first.getByRole("button", { name: "No longer first" }).click();
  await expect(first).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Put first" })).toBeVisible();
  await open(page, "plans");
  await expect(row).toContainText("Not begun");
  const next = await kiln.use("tickets_ready", { team: "glazery" });
  expect(next.tickets.map((x: { title: string }) => x.title)).toEqual(["Shape the bowls", "Pack the tiles"]);
});
