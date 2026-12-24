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

test("the command menu finds what is on no first page", async ({ page, request }) => {
  // What is written is found within a minute.
  test.setTimeout(90_000);
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Aspen", handle: "aspen" }).catch(() => undefined);
  const ticket = await boss.use("tickets_create", { team: "aspen", title: "Oil the weathercock" });
  await signIn(page);
  // As if thousands of tickets were newer than this one.
  await page.route(`**/api/v1/${org}/tickets.list`, async (route) => {
    const answer = await (await route.fetch()).json();
    await route.fulfill({ json: { ...answer, output: { ...answer.output, items: [] } } });
  });
  await open(page, "");
  await expect(async () => expect((await boss.use("search_find", { text: "weathercock" })).items).toHaveLength(1)).toPass({ timeout: 60_000 });
  await page.locator("#main h1").first().waitFor();
  await page.keyboard.press("Control+k");
  await page.getByRole("combobox", { name: "Find, do or ask" }).fill("weathercock");
  await page.getByRole("option", { name: /^Oil the weathercock/ }).click();
  await expect(page).toHaveURL(new RegExp(`/tickets/t/${ticket.id}$`));
  // Teams are found too, by reading all of them.
  await page.keyboard.press("Control+k");
  await page.getByRole("combobox", { name: "Find, do or ask" }).fill("aspen");
  await page.getByRole("option", { name: "Aspen", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Aspen", exact: true })).toBeVisible();
});
