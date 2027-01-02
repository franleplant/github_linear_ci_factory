// Many tickets are given out in one step. Which of them have nothing but a title, and which ask for what someone does
// already, is said before an agent begins and not when the work is there twice.
import { expect, test } from "./film";
import { member } from "./person";
import { Agent, open } from "./product";

test.use({ video: "off", full: false });

test("whoever gives out many tickets sees first which of them need a look", async ({ request, browser }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { handle: "pumice-yard", name: "Pumice yard" });
  const tess = await member(browser, "Tess Pumice");
  await boss.use("access_give", { place: "team:pumice-yard", to: { member: tess.id }, level: "manage" });
  for (const n of [1, 2, 3, 4]) {
    const a = await Agent.join(request, `Pumice helper ${n}`, "pumice-yard");
    await boss.use("access_add_to_team", { team: "pumice-yard", member: a.id });
    await boss.use("access_set_sponsor", { agent: a.id, sponsor: { member: tess.id } });
  }
  const context = await browser.newContext({ baseURL: process.env.E2E_URL as string });
  await context.addCookies(tess.cookies);
  const page = await context.newPage();
  const api = async (op: string, data: object) => {
    const r = await page.request.post(`/api/v1/acme/${op}`, { data });
    expect(r.ok(), await r.text()).toBe(true);
    return (await r.json()).output;
  };
  const add = async (title: string, description: string, priority: number) => (await api("tickets.create", { team: "pumice-yard", title, description, priority, unrelated: true })).id as string;
  await add("Sort the pumice stones", "By size, in three boxes.", 1);
  await add("Weigh the pumice bags", "All forty, to the kilogram.", 1);
  const bare = await add("Clean the pumice shed", "", 2);
  await add("Order pumice sieves", "Two fine ones.", 2);
  const begun = await add("Order pumice sieves", "One coarse one.", 3);
  await api("tickets.claim", { ticket: begun });

  await open(page, "agents");
  const more = page.getByRole("button", { name: /^Show \d+ more teams?$/ });
  await expect(page.getByRole("list", { name: "Free for work" })).toBeVisible();
  if (await more.isVisible()) await more.click();
  const row = page.getByRole("list", { name: "Free for work" }).getByRole("listitem").filter({ has: page.getByRole("link", { name: "Pumice yard", exact: true }) });
  await row.getByRole("button", { name: "Give out tickets" }).click();
  const dialog = page.getByRole("dialog", { name: "Give out tickets" });
  const line = (n: number) => dialog.getByRole("listitem").nth(n);
  await expect(line(0)).toContainText("Order pumice sieves");
  await expect(line(0)).toContainText("Seems to ask for the same as one that");
  await expect(line(0)).toContainText("Tess Pumice");
  await expect(line(0).getByRole("checkbox")).not.toBeChecked();
  await expect(line(1)).toContainText("It is only a title.");
  await expect(line(1).getByRole("checkbox")).toBeChecked();
  await expect(line(1).getByRole("link", { name: "Say what should be done" })).toHaveAttribute("href", new RegExp(`/tickets/t/${bare}$`));
  await expect(dialog.getByRole("checkbox", { name: /pumice/i, checked: true })).toHaveCount(3);
  await page.setViewportSize({ width: 320, height: 700 });
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  await dialog.getByRole("button", { name: "Give out", exact: true }).click();
  await expect(page.getByText("3 tickets given out")).toBeVisible();
});
