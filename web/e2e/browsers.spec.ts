// The same work in the engines of the other main browsers, and on a phone (QUAL-7).
import { expect, test } from "./film";
import { Agent, open, signIn } from "./product";
import { fits, settle, views } from "./views";

test.describe.configure({ mode: "parallel", timeout: 300_000 });
test.use({ video: "off" });

test("every view opens, fits, and reports no error", async ({ page }) => {
  const wrong: string[] = [];
  page.on("pageerror", (e) => {
    // WebKit says the first about requests that end because the page is left. The second is a notice
    // and no fault: a size changed again while sizes were being told, and is told in the next frame.
    if (!/due to access control checks\.$|^ResizeObserver loop completed with undelivered notifications\.$/.test(e.message)) wrong.push(`${page.url()}: ${e.message}`);
  });
  for (const { path } of await views(page)) {
    await open(page, path);
    await settle(page);
    await expect(page.locator("#main h1").first(), path).toBeVisible();
    await expect(page.locator('#main [data-state="error"], #main [data-state="offline"]'), path).toHaveCount(0);
    await fits(page, path);
  }
  expect(wrong).toEqual([]);
});

test("a person writes a ticket, sees an agent take it, and finds it again", async ({ page, request }, info) => {
  const agent = await Agent.join(request, `Ada in ${info.project.name}`, "core");
  const title = `Written in ${info.project.name}`;
  await signIn(page);
  await open(page, "tickets");
  await page.getByRole("button", { name: "New ticket" }).click();
  await page.getByRole("textbox", { name: "Title" }).fill(title);
  await page.getByRole("button", { name: "Create ticket" }).click();
  await expect(page.getByRole("heading", { name: title })).toBeVisible();
  await agent.use("tickets_claim", { ticket: page.url().split("/").pop() });
  await expect(page.locator(".facts")).toContainText(`In progress, Ada in ${info.project.name}`);
  await page.getByRole("button", { name: /^Find/ }).filter({ visible: true }).click();
  await page.getByRole("combobox", { name: "Find a page, action or object" }).fill(title);
  await page.getByRole("option", { name: new RegExp(`^${title}`) }).click();
  await expect(page.getByRole("heading", { name: title })).toBeVisible();
  await page.screenshot({ path: `../evidence-out/${info.project.name.toLowerCase()}.png` });
});
