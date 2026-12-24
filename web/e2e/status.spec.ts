// Whether the service works (ADM-12): for all of it on one page, and in place where a part does not.
import { expect, test } from "./film";
import { open, signIn } from "./product";

test("a part that does not work says so on the pages that need it", async ({ page }) => {
  let broken = false;
  await page.route("**/status.get", async (route) => {
    const answer = await route.fetch();
    const body = await answer.json();
    if (broken) {
      const search = body.output.parts.find((x: { name: string }) => x.name === "Search");
      search.state = "failing";
      body.output.all_working = false;
    }
    await route.fulfill({ response: answer, json: body });
  });
  await signIn(page, "status");
  await page.getByText(/^\d+ parts work$/).click();
  await expect(page.getByText("Database", { exact: true })).toBeVisible();
  await expect(page.getByText(/^Not working now/)).toHaveCount(0);
  broken = true;
  await open(page, "search");
  await expect(page.getByText(/Not working now: Search\./)).toBeVisible();
  await page.getByRole("status").getByRole("link", { name: "Status" }).click();
  await expect(page).toHaveURL(/\/status$/);
  // Until it is read, the page before it is still there, which is called Search.
  await expect(page.getByRole("heading", { name: "Status", exact: true })).toBeVisible();
  await expect(page.getByRole("main").getByText("Search", { exact: true })).toBeVisible();
  await open(page, "docs");
  await expect(page.getByText(/^Not working now/)).toHaveCount(0);
});
