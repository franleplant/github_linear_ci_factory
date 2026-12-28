// What explains waits behind a mark, and what a row leaves out comes for whoever stays on it (QUAL-6, QUAL-7).
import { expect, test } from "./film";
import { Agent, open, signIn } from "./product";

test.use({ video: "off", full: false });
const goalSays = "What several projects together should achieve.";

test("an explanation opens under the pointer and with the keyboard, and Escape closes only it", async ({ page, request }) => {
  const sam = Agent.owner(request);
  await sam.use("access_create_team", { name: "Lamp room", handle: "lamp-room" });
  await sam.use("tickets_create", { team: "lamp-room", title: "Trim the wick at dusk", unrelated: true });
  await signIn(page);
  await open(page, "plans");
  await page.getByRole("button", { name: "More actions" }).click();
  await page.getByRole("button", { name: /^New (goal|initiative)/ }).click();
  const form = page.getByRole("dialog");
  const about = form.getByRole("button", { name: "What this means" });
  const tip = page.getByRole("tooltip").filter({ hasText: goalSays });
  await expect(tip).toBeHidden();
  // Whoever hears the page hears it with the field, without opening anything.
  await expect(form.getByRole("textbox", { name: "Goal optional" })).toHaveAccessibleDescription(goalSays);

  await about.hover();
  await expect(tip).toBeVisible();
  await form.getByLabel("Name").hover();
  await expect(tip).toBeHidden();

  await about.focus();
  await page.keyboard.press("Enter");
  await expect(tip).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(tip).toBeHidden();
  await expect(form).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(form).toHaveCount(0);

  // A row says more to whoever stays on it, and nothing to whoever passes.
  await open(page, "tickets/lamp-room");
  const row = page.getByRole("listitem").filter({ hasText: "Trim the wick at dusk" });
  await row.hover();
  await expect(row.locator(".peek-box")).toBeVisible();
  await expect(row.locator(".peek-box")).toContainText("Priority");
  await page.getByRole("heading", { level: 1 }).hover();
  await expect(row.locator(".peek-box")).toBeHidden();
});

test.describe("on a phone", () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
  test("a tap opens an explanation on the screen, and a tap elsewhere closes it", async ({ page }) => {
    await signIn(page);
    await open(page, "plans");
    await page.getByRole("button", { name: "More actions" }).tap();
    await page.getByRole("button", { name: /^New (goal|initiative)/ }).tap();
    const form = page.getByRole("dialog");
    await form.getByRole("button", { name: "What this means" }).tap();
    const tip = page.getByRole("tooltip").filter({ hasText: goalSays });
    await expect(tip).toBeInViewport({ ratio: 1 });
    await form.getByLabel("Name").tap();
    await expect(tip).toBeHidden();
  });
});
