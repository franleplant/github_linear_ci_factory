// Setting up a new Plumbline, as whoever installs it does. Every other script begins where this ends.
import { createHash } from "node:crypto";
import { expect, say, test } from "./film";
import { Keys, signUp } from "./person";
import { EMPTY, keepOwner, org } from "./product";

test("whoever installs Plumbline creates an account and an organization, and owns it", { tag: "@film" }, async ({ page }) => {
  await Keys.on(page);
  await page.goto("/");
  await expect(page.getByRole("heading", { name: "Set up Plumbline" })).toBeVisible();
  await page.screenshot({ path: "../evidence-out/setup.png" });
  await say(page, "A new Plumbline. Whoever installed it creates their account, with a passkey.");
  await signUp(page, "Sam", "sam@example.com");

  await say(page, "Then their organization.");
  await page.getByRole("button", { name: "New organization" }).click();
  await page.getByRole("textbox", { name: "Name", exact: true }).fill(org);
  await page.getByRole("button", { name: "Create organization" }).click();
  await page.getByRole("link", { name: org }).click();
  await page.getByRole("link", { name: "Members" }).first().click();
  await expect(page.locator(".row").filter({ hasText: "Sam" })).toContainText("Owner");
  await say(page, "They own it, and can invite others.");

  // Everyone after them is asked to sign in.
  const next = await page.request.post("/auth/start", { data: {} });
  expect(await next.json()).toMatchObject({ new: false });

  // For the check of what a new organization shows.
  const empty = await page.request.post("/api/v1/-/account.create_organization", { data: { name: EMPTY, handle: EMPTY } });
  expect(empty.ok(), await empty.text()).toBe(true);
  // For the scripts that act as programs.
  const hash = createHash("sha256").update(process.env.E2E_TOKEN ?? "").digest("hex");
  const made = await page.request.post(`/api/v1/${org}/access.add_token`, { data: { name: "Scripts", hash } });
  expect(made.ok(), await made.text()).toBe(true);
  await keepOwner(page);
});
