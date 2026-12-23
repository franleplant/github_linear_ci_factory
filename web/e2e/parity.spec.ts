import { execFileSync } from "node:child_process";
import { expect, test } from "@playwright/test";
import { org, signIn } from "./product";

const terminal = (command: string) =>
  execFileSync("sh", ["-c", command], {
    encoding: "utf8",
    env: {
      ...process.env,
      PATH: `${process.cwd()}/../target/release:${process.env.PATH}`,
      PLUMBLINE_URL: process.env.E2E_URL,
      PLUMBLINE_ORG: org,
      PLUMBLINE_TOKEN: process.env.E2E_TOKEN,
    },
  });

test("anyone can read the documentation and see what agents can do, without signing in", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("link", { name: "Read the documentation" }).click();
  await expect(page.getByRole("heading", { name: "Start here" })).toBeVisible();
  await page.getByRole("link", { name: "What agents can do" }).first().click();
  await expect(page.getByRole("heading", { name: "Left to a person" })).toBeAttached();
  await expect(page.getByRole("cell", { name: "tickets_claim_next", exact: true })).toBeVisible();
  await page.screenshot({ path: "../evidence-out/parity.png" });
  await page.waitForTimeout(800);

  await page.getByLabel("Search help").pressSequentially("circle refused", { delay: 40 });
  await page.getByRole("link", { name: "Tickets, Plan work" }).click();
  await expect(page.getByRole("heading", { name: "Plan work" })).toBeVisible();
  await page.screenshot({ path: "../evidence-out/help.png" });
  await page.waitForTimeout(800);
});

test("whatever is on screen can be copied as a call, and the call gives the same", async ({ page, context }) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await signIn(page);
  const nav = page.getByRole("navigation", { name: "Areas" }).filter({ visible: true });
  const show = async () => {
    await page.getByRole("contentinfo").getByRole("button").click();
    await page.getByRole("menuitem", { name: "This page for an agent" }).click();
    await expect(page.getByRole("dialog").getByRole("heading", { name: "What it shows" })).toBeVisible();
  };
  await expect(nav.getByRole("link").first()).toBeVisible();
  // Every area, whichever there are.
  for (const link of await nav.getByRole("link").all()) {
    await link.click();
    await show();
    await page.waitForTimeout(500);
    await page.keyboard.press("Escape");
  }

  await nav.getByRole("link", { name: "Members" }).click();
  await show();
  await page.getByText("Command line", { exact: true }).click();
  await page.getByRole("button", { name: "Copy request Members" }).click();
  await page.screenshot({ path: "../evidence-out/show-the-calls.png" });
  await page.waitForTimeout(800);
  const command = await page.evaluate(() => navigator.clipboard.readText());
  expect(command).toBe("plumbline access members");
  expect(terminal(command)).toContain("Sam");

  await page.getByText("MCP", { exact: true }).click();
  await page.getByRole("button", { name: "Copy request Members" }).click();
  const request = JSON.parse(await page.evaluate(() => navigator.clipboard.readText()));
  expect(request.params).toEqual({ name: "access_members", arguments: {} });
});
