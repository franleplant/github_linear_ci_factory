import { expect, say, test } from "./film";
import { Agent, open, signIn, signInToEmpty } from "./product";

const PLACES = ["Now", "Work", "Agents", "Talk"];

test("a few main screens lead to every page there is", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Front desk", handle: "desk", visibility: "organization" }).catch(() => undefined);
  await signIn(page);
  const main = page.getByRole("navigation", { name: "Main screens" });
  await say(page, "The menu has a few places. Sam opens Work.");
  await main.getByRole("link", { name: "Work" }).click();
  await expect(main.getByRole("link", { name: "Work" })).toHaveAttribute("aria-current", "true");
  await say(page, "What belongs to it is one step away while Sam is there.");
  await page.getByRole("navigation", { name: "Work", exact: true }).getByRole("link", { name: "Tickets" }).click();
  await expect(page.getByRole("heading", { name: "Tickets", exact: true })).toBeVisible();
  await expect(main.getByRole("link", { name: "Work" })).toHaveAttribute("aria-current", "true");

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
    await expect.soft(bar.getByRole("button", { name: "Find" }), path).toBeInViewport({ ratio: 1 });
  }
});

test("without a model the box still finds pages, and says that it cannot answer", async ({ page }) => {
  // Nobody connected a model in this organization.
  await signInToEmpty(page);
  await page.setViewportSize({ width: 390, height: 844 });
  await page.locator(".bar").getByRole("button", { name: "Find" }).click();
  const box = page.getByRole("combobox", { name: "Find, do or ask" });
  await box.fill("Who feeds the parrot?");
  await expect(page.getByText("To ask or tell in your own words, an administrator has to connect a model.")).toBeVisible();
  await expect(page.getByRole("option", { name: /^Ask/ })).toHaveCount(0);
  await expect(page.getByRole("option", { name: /^Do/ })).toHaveCount(0);
  await box.fill("members");
  await box.press("Enter");
  await expect(page.getByRole("heading", { name: "Members", exact: true })).toBeVisible();
});
