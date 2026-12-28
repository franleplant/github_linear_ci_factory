import { expect, say, test } from "./film";
import { Agent, open, signIn, signInToEmpty } from "./product";

const PLACES = ["Inbox", "Tickets", "Pull requests", "Agents", "Chat"];

test("the menu says where someone began, and the edges what they opened since", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Front desk", handle: "desk", visibility: "organization" }).catch(() => undefined);
  const project = (await boss.use("projects_create", { name: "Welcome everyone", goal: "Nobody waits at the door.", teams: ["desk"] })).id as string;
  await boss.use("tickets_create", { team: "desk", title: "Polish the bell", project });
  await signIn(page);
  const main = page.getByRole("navigation", { name: "Main screens" }).filter({ visible: true });
  const edges = page.getByRole("navigation", { name: "Where you came from" });
  const goals = main.getByRole("link", { name: "Goals" });
  const title = (name: string) => page.getByRole("heading", { level: 1, name, exact: true });

  await say(page, "Sam begins at Goals. The menu marks it.");
  await goals.click();
  await expect(goals).toHaveAttribute("aria-current", "true");
  await page.getByRole("main").getByRole("link", { name: "Welcome everyone" }).click();
  await expect(title("Welcome everyone")).toBeVisible();
  await say(page, "One step in, the menu still says where Sam began. Nothing else says it again.");
  await expect(goals).toHaveAttribute("aria-current", "true");
  await expect(edges).toHaveCount(0);

  await page.getByRole("main").getByRole("link", { name: "Polish the bell" }).click();
  await expect(title("Polish the bell")).toBeVisible();
  await say(page, "The goal folds into an edge beside the ticket. It leads back.");
  await expect(goals).toHaveAttribute("aria-current", "true");
  await expect(main.getByRole("link", { name: "Tickets" })).not.toHaveAttribute("aria-current");
  await expect(edges.getByRole("button")).toHaveText(["Welcome everyone"]);
  await edges.getByRole("button").click();
  await expect(title("Welcome everyone")).toBeVisible();
  await say(page, "Pressing what the menu marks goes back to where Sam began.");
  await goals.click();
  await expect(title("Goals")).toBeVisible();
});

test("a few main screens lead to every page there is", async ({ page }) => {
  await signIn(page);
  const main = page.getByRole("navigation", { name: "Main screens" }).filter({ visible: true });
  await main.getByRole("link", { name: "More" }).click();
  await say(page, "Everything that is needed less often is on one page, and can be searched.");
  await page.getByRole("searchbox", { name: "Find a page" }).fill("mem");
  await expect(page.locator(".everything").getByRole("link")).toHaveCount(1);
  await page.locator(".everything").getByRole("link", { name: "Members" }).click();
  await expect(page.getByRole("heading", { name: "Members", exact: true })).toBeVisible();
});

test("the main screens are on every page, also on a narrow phone", async ({ page }) => {
  await signIn(page);
  await page.setViewportSize({ width: 320, height: 700 });
  await open(page, "more");
  await expect(page.locator(".everything a").first()).toBeVisible();
  const paths = await page.locator(".everything a").evaluateAll((all) => all.map((a) => (a as HTMLAnchorElement).pathname));
  expect(new Set(paths).size).toBe(paths.length);
  expect(paths.length).toBeGreaterThan(8);
  for (const path of paths) {
    await page.goto(path);
    await expect(page.locator("#main h1").first()).toBeVisible();
    const bar = page.locator(".bar");
    for (const name of [...PLACES, "More"]) await expect.soft(bar.getByRole("link", { name }), path).toBeInViewport({ ratio: 1 });
    await expect.soft(page.getByRole("button", { name: "Find or ask" }).filter({ visible: true }), path).toBeInViewport({ ratio: 1 });
  }
});

test("without a model the box still finds pages, and says that it cannot answer", async ({ page }) => {
  // Nobody connected a model in this organization.
  await signInToEmpty(page);
  await page.setViewportSize({ width: 390, height: 844 });
  await page.locator(".way-find").click();
  const box = page.getByRole("combobox", { name: "Find, do or ask" });
  await box.fill("Who feeds the parrot?");
  await expect(page.getByText("To ask or tell in your own words, an administrator has to connect a model.")).toBeVisible();
  await expect(page.getByRole("option", { name: /^Ask/ })).toHaveCount(0);
  await expect(page.getByRole("option", { name: /^Do/ })).toHaveCount(0);
  await box.fill("members");
  await box.press("Enter");
  await expect(page.getByRole("heading", { name: "Members", exact: true })).toBeVisible();
});
