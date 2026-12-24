import { expect, test } from "./film";
import { Agent, open, org, signIn } from "./product";

test("a list is read to its end, and not only its first page", async ({ page, request }) => {
  const boss = Agent.owner(request);
  for (const [name, handle] of [["Aspen", "aspen"], ["Zelkova", "zelkova"]]) await boss.use("access_create_team", { name, handle, visibility: "organization" });
  const all = (await boss.use("access_teams", {})).items as { name: string }[];
  // The server gives a hundred at a time. Here it is one, so that nobody has to create a hundred.
  await page.route(`**/api/v1/${org}/access.teams`, async (route) => {
    const at = Number(route.request().postDataJSON().after ?? 0);
    const answer = await (await route.fetch({ postData: "{}" })).json();
    const next = at + 1 < all.length ? String(at + 1) : null;
    await route.fulfill({ json: { ...answer, current: null, output: { items: answer.output.items.slice(at, at + 1), next } } });
  });
  await signIn(page);
  await open(page, "workflows/new");
  await page.getByRole("button", { name: /^Belongs to/ }).click();
  for (const team of all) await expect(page.getByRole("menuitem", { name: team.name, exact: true })).not.toHaveCount(0);
  await page.getByRole("menuitem", { name: "Zelkova" }).click();
  await expect(page.getByText("Belongs to Zelkova")).toBeVisible();
});
