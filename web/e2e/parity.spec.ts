import { execFileSync } from "node:child_process";
import { expect, say, test } from "./film";
import { open, org, signIn, goTo } from "./product";

const terminal = (command: string) =>
  execFileSync("sh", ["-c", command], {
    encoding: "utf8",
    env: {
      ...process.env,
      PATH: `${process.env.BUILT}:${process.env.PATH}`,
      PLUMBLINE_URL: process.env.E2E_URL,
      PLUMBLINE_ORG: org,
      PLUMBLINE_TOKEN: process.env.E2E_TOKEN,
    },
  });

test("anyone can read the documentation and see what agents can do, without signing in", { tag: "@film" }, async ({ page }) => {
  await page.goto("/");
  await say(page, "Anyone can read how Plumbline works, without an account.");
  await page.getByRole("link", { name: "Read the documentation" }).click();
  await expect(page.getByRole("heading", { name: "Start here" })).toBeVisible();
  await say(page, "One page lists everything on screen, and the same thing for an agent and for a terminal.");
  await page.getByRole("link", { name: "What agents can do" }).first().click();
  await expect(page.getByRole("heading", { name: "Left to a person" })).toBeAttached();
  await expect(page.getByRole("cell", { name: "tickets_claim_next", exact: true })).toBeVisible();
  await page.screenshot({ path: "../evidence-out/parity.png" });

  await say(page, "The page is made from the product itself, so it cannot be out of date. Guides can be searched too.");
  await page.getByLabel("Search help").fill("circle refused");
  await page.getByRole("link", { name: "Tickets, Plan work" }).click();
  await expect(page.getByRole("heading", { name: "Plan work" })).toBeVisible();
  await page.screenshot({ path: "../evidence-out/help.png" });
});

test("whatever is on screen can be copied as a call, and the call gives the same", { tag: "@film" }, async ({ page, context }) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await signIn(page);
  const show = async () => {
    await page.getByRole("contentinfo").getByRole("button").click();
    await page.getByRole("menuitem", { name: "This page for an agent" }).click();
    await expect(page.getByRole("dialog").getByRole("heading", { name: "What it shows" })).toBeVisible();
  };
  await open(page, "more");
  await expect(page.locator(".everything a:visible").first()).toBeVisible();
  const names = await page.locator(".everything a:visible").allTextContents();
  // What the menu has is not on the page More again.
  names.push("Inbox", "Tickets", "Pull requests", "Agents", "Chat", "Goals", "Code", "Workflows");
  expect(names.length).toBeGreaterThan(5);
  await say(page, "On every page, Sam can see how an agent would do the same.");
  // Every area, whichever there are.
  for (const name of names) {
    await goTo(page, name);
    await show();
    await page.keyboard.press("Escape");
  }

  await goTo(page, "Members");
  await show();
  await say(page, "The same page as a command. Sam copies it and runs it in a terminal, and gets the same members.");
  await page.getByText("Command line", { exact: true }).click();
  await page.getByRole("button", { name: "Copy request Members" }).click();
  await page.screenshot({ path: "../evidence-out/show-the-calls.png" });
  const command = await page.evaluate(() => navigator.clipboard.readText());
  expect(command).toBe("plumbline access members --limit 10000");
  expect(terminal(command)).toContain("Sam");

  await say(page, "And as a request over MCP, for an agent.");
  await page.getByText("MCP", { exact: true }).click();
  await page.getByRole("button", { name: "Copy request Members" }).click();
  const request = JSON.parse(await page.evaluate(() => navigator.clipboard.readText()));
  expect(request.params).toEqual({ name: "access_members", arguments: { limit: 10_000 } });
});
