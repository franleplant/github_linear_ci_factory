import { expect, test } from "./film";
import { member } from "./person";
import { Agent } from "./product";

test.use({ video: "off", full: false });

test("agents without work are seen with the reason, and given tickets in one step", async ({ request, browser }) => {
  const boss = Agent.owner(request);
  for (const [handle, name] of [["stove-room", "Stove room"], ["glazing", "Glazing"], ["crate-makers", "Crate makers"]]) await boss.use("access_create_team", { handle, name });
  const vera = await member(browser, "Vera Kiln");
  for (const at of ["stove-room", "glazing", "crate-makers"]) await boss.use("access_give", { place: `team:${at}`, to: { member: vera.id }, level: "manage" });
  const join = async (name: string, team: string) => {
    const a = await Agent.join(request, name, team);
    await boss.use("access_add_to_team", { team, member: a.id });
    await boss.use("access_set_sponsor", { agent: a.id, sponsor: { member: vera.id } });
    return a;
  };
  const stoker = await join("Kiln stoker", "stove-room");
  const stacker = await join("Kiln stacker", "stove-room");
  await join("Kiln sweeper", "stove-room");
  await join("Glaze mixer", "glazing");
  await join("Crate nailer", "crate-makers");
  const add = async (team: string, title: string, more: object = {}) => (await boss.use("tickets_create", { team, title, unrelated: true, ...more })).id as string;
  const fire = await add("stove-room", "Fire the large plates", { priority: 1 });
  const chart = await add("stove-room", "Write the chart of colors", { priority: 4 });
  await add("glazing", "Mix the blue", { blocked_by: [chart] });
  await add("crate-makers", "Crates for the fair", { backlog: true });

  const context = await browser.newContext({ baseURL: process.env.E2E_URL! });
  await context.addCookies(vera.cookies);
  const page = await context.newPage();
  await page.goto(`/${process.env.E2E_ORG}/home`);
  await expect(page.locator("details.folded").filter({ hasText: "Your agents" })).toContainText("5 without work");

  await page.goto(`/${process.env.E2E_ORG}/agents`);
  const list = page.getByRole("list", { name: "Free for work" });
  await expect(list).toBeVisible();
  // Other scripts leave agents of other teams behind.
  const more = page.getByRole("button", { name: /^Show \d+ more teams?$/ });
  if (await more.isVisible()) await more.click();
  const row = (team: string) => list.getByRole("listitem").filter({ has: page.getByRole("link", { name: team, exact: true }) });
  await expect(row("Stove room")).toContainText("2 tickets are ready, and nobody took them");
  await expect(row("Glazing")).toContainText("1 ticket waits. First comes");
  await expect(row("Glazing")).toContainText("Write the chart of colors, which nobody has");
  await expect(row("Crate makers").getByRole("link", { name: "Look at the backlog" })).toBeVisible();

  // What the glaze waits for goes out first, although the plates are more urgent.
  await row("Stove room").getByRole("button", { name: "Give out tickets" }).click();
  const dialog = page.getByRole("dialog", { name: "Give out tickets" });
  await expect(dialog.getByRole("listitem").first()).toContainText(/Kiln stacker.*Write the chart of colors/);
  await expect(dialog.getByRole("listitem").nth(1)).toContainText(/Kiln stoker.*Fire the large plates/);
  await expect(dialog).toContainText("For 1 agent nothing is left.");
  await dialog.getByRole("checkbox").nth(1).uncheck();
  await dialog.getByRole("button", { name: "Give out", exact: true }).click();
  await expect(page.getByText("1 ticket given out")).toBeVisible();
  await expect(row("Stove room")).toContainText("1 ticket is ready");
  await expect(row("Glazing")).toContainText("with");
  const took = await stacker.use("tickets_claim_next", { team: "stove-room" });
  expect([took.ticket.id, took.because]).toEqual([chart, "It is assigned to you."]);

  // On a phone, from the page of one agent.
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto(`/${process.env.E2E_ORG}/agents/a/${stoker.id}`);
  await page.getByRole("button", { name: "Give it the next one" }).click();
  await expect(page.getByText(/^It was given/)).toContainText("did not begin");
  expect((await stoker.use("tickets_claim_next", { team: "stove-room" })).ticket.id).toBe(fire);
  await context.close();
});
