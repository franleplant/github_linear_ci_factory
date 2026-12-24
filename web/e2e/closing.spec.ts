// Deleting an organization, and getting it back (ACC-13).
import { randomBytes } from "node:crypto";
import { expect, say, test } from "./film";
import { signIn } from "./product";

test("an owner deletes an organization, and restores it", { tag: "@film" }, async ({ page }) => {
  await signIn(page);
  const name = `old-${randomBytes(3).toString("hex")}`;
  const made = await page.request.post("/api/v1/-/account.create_organization", { data: { name, handle: name } });
  expect(made.ok(), await made.text()).toBe(true);
  await page.goto(`/${name}/organization`);
  await page.getByRole("button", { name: "Delete organization" }).click();
  await say(page, "Only an owner can delete an organization, and has to type its name.");
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("textbox").fill(name);
  await dialog.getByRole("button", { name: "Delete organization" }).click();
  await expect(page).toHaveURL(/\/account/);
  const row = page.locator("li, .row").filter({ hasText: name }).last();
  await expect(row.getByRole("button", { name: "Restore" })).toBeVisible();
  const read = await page.request.post(`/api/v1/${name}/access.teams`, { data: {} });
  expect(read.ok()).toBe(false);
  await say(page, "It stops at once for everyone. For 30 days an owner can restore it.");
  await row.getByRole("button", { name: "Restore" }).click();
  await expect(row.getByRole("link", { name })).toBeVisible();
  await say(page, "It is back, with everything in it.");
});
