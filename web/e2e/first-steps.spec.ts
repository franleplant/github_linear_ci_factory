// First use (NAV-10): a new organization makes the sample project, and merges its first change.
import { randomBytes } from "node:crypto";
import { expect, say, test } from "./film";
import { signIn } from "./product";

test("a new organization has a sample project that works, and merges its first change", { tag: "@film" }, async ({ page }) => {
  await signIn(page);
  const name = `cafe-${randomBytes(3).toString("hex")}`;
  const made = await page.request.post("/api/v1/-/account.create_organization", { data: { name, handle: name } });
  expect(made.ok(), await made.text()).toBe(true);

  await page.goto(`/${name}/`);
  await expect(page.getByRole("heading", { name: "First steps" })).toBeVisible();
  await say(page, "A new organization says what it can begin with.");
  await expect(page.getByRole("link", { name: "Import", exact: true })).toBeVisible();
  await say(page, "The sample project shows each area with real content.");
  await page.getByRole("button", { name: "Make sample project" }).click();
  const sample = page.getByRole("list", { name: "In the sample" });
  await expect(sample).toBeVisible({ timeout: 60_000 });
  await say(page, "It is made the way people and agents work here, so everything in it is real.");

  await sample.getByRole("link", { name: /The agent's pull request/ }).click();
  await expect(page.getByRole("heading", { name: "Refuse a payment that is too small" })).toBeVisible();
  await expect(page.getByText("Paying too little is refused, and the missing amount is named.").first()).toBeVisible();
  await expect(page.getByText("No result yet")).toHaveCount(0);
  await expect(page.getByText(/^All 2 claims are supported/)).toBeVisible();
  await say(page, "An agent opened this pull request. What it claims comes first, each with the test it rests on.");
  await page.getByRole("button", { name: /^Merge/ }).first().click();
  const sure = page.getByRole("alertdialog");
  await sure.getByRole("button", { name: /^Merge/ }).click();
  await expect(page.getByText("Merged", { exact: true }).first()).toBeVisible();
  await say(page, "That was the first merged change.");

  await page.goto(`/${name}/start`);
  await expect(page.getByRole("listitem").filter({ hasText: "Merge its change" })).toContainText("Done");
  await page.getByRole("button", { name: "Remove sample project" }).click();
  await sure.getByRole("button", { name: "Remove sample project" }).click();
  await expect(page.getByRole("button", { name: "Make sample project" })).toBeVisible({ timeout: 60_000 });
  await say(page, "Whoever has seen enough removes it again.");
});
