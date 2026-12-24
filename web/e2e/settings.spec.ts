// Every setting in one place, and what an organization allows at most (ADM-1, ADM-2).
import { randomBytes } from "node:crypto";
import { expect, say, test } from "./film";
import { signIn } from "./product";

test("a policy holds in every repository, and settings say where a value comes from", { tag: "@film" }, async ({ page }) => {
  await signIn(page);
  // One of its own, because a policy holds for all that others do.
  const name = `rules-${randomBytes(3).toString("hex")}`;
  const use = async (op: string, data: object, org = name) => {
    const answer = await page.request.post(`/api/v1/${org}/${op}`, { data });
    expect(answer.ok(), await answer.text()).toBe(true);
    return (await answer.json()).output;
  };
  await use("account.create_organization", { name, handle: name }, "-");
  await page.goto(`/${name}/`);
  await expect(page.getByRole("navigation", { name: "Main screens" }).first()).toBeVisible();
  await use("access.create_team", { name: "Core", handle: "core" });
  const repo = await use("code.create", { name: "tower", visibility: "public" });
  await page.goto(`/${name}/settings`);
  await say(page, "Every setting is on one page, for the organization, teams, repositories and yourself.");
  await page.getByLabel("Find a setting").fill("public");
  await expect(page.locator(".every-setting li").first()).toBeVisible();
  await say(page, "It is found by any word in it.");
  await page.getByLabel("Find a setting").fill("invite");
  await expect(page.getByRole("link", { name: "Members", exact: true })).toBeVisible();
  await page.getByLabel("Find a setting").fill("dark theme");
  await page.getByRole("button", { name: "Appearance and language" }).click();
  await expect(page.getByRole("dialog", { name: "Appearance and language" }).getByLabel("Dark")).toBeVisible();
  await page.keyboard.press("Escape");

  await page.getByRole("link", { name: "Policy", exact: true }).first().click();
  await page.getByRole("button", { name: "Set policy" }).click();
  await say(page, "A policy says what is allowed at most, in every repository and team at once.");
  await page.getByLabel("Nothing is public").check();
  await page.getByLabel("Nothing merges without a person").check();
  await page.getByLabel("Who may open workbenches").selectOption({ label: "People who can only read it too" });
  await page.getByLabel("Why").fill("We are not ready to show our work");
  await page.getByRole("button", { name: "Save policy" }).click();
  await expect(page.getByRole("list", { name: "What holds here" })).toContainText("People who can only read the code may open workbenches.");

  await page.goto(`/${name}/settings?in=repo:${repo.id}`);
  await expect(page.locator(".every-setting")).toContainText("From the organization");
  await say(page, "A repository shows what it has from the organization. It can be stricter, and never looser.");
});
