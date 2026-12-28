// Whoever leads a project that misses its date sees by how much and why, tries what it would mean to
// leave work out, does it, and takes one thing back (PLAN-6, PLAN-9, PLAN-16).
import { expect, test } from "./film";
import { member } from "./person";
import { Agent, asSam, org } from "./product";

const day = (ahead: number): string => new Date(Date.now() + ahead * 86_400_000).toISOString().slice(0, 10);

test.use({ video: "off", full: false });

test("whoever leads a late project sees why, leaves work out and takes one thing back", async ({ browser, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Ferry", handle: "crossing", visibility: "organization" });
  const lead = await member(browser, "Imke Ferry");
  await asSam(request, "access_give", { place: "team:crossing", to: { member: lead.id }, level: "manage" });
  const goal = await boss.use("initiatives_create", { name: "Cross in the rain", teams: ["crossing"], target: day(60) });
  const { id: project } = await boss.use("projects_create", { name: "Dry decks", goal: "Nobody gets wet.", teams: ["crossing"], lead: lead.id, initiative: goal.id, state: "active", target: day(-9) });
  const cabins = await boss.use("projects_create", { name: "Warm cabins", teams: ["crossing"], lead: lead.id, initiative: goal.id, after: [project], state: "active" });
  await boss.use("tickets_create", { team: "crossing", title: "Heat the ferry cabins", project: cabins.id, unrelated: true });
  const make = async (title: string): Promise<string> => (await boss.use("tickets_create", { team: "crossing", title, project, unrelated: true })).id;
  const [roof, , paint, flags] = [await make("Mend the ferry roof"), await make("Seal the ferry doors"), await make("Paint the ferry roof"), await make("Hang the ferry flags")];
  await boss.use("tickets_link", { ticket: paint, kind: "blocked_by", other: roof });
  const helper = await Agent.join(request, "Ferry helper", "crossing");
  await helper.use("tickets_claim", { ticket: roof });
  // Someone else than its lead moves the date, and it is still not enough.
  await boss.use("projects_edit", { project, target: day(-2) });

  const context = await browser.newContext({ viewport: { width: 390, height: 844 } });
  await context.addCookies(lead.cookies);
  const page = await context.newPage();
  await page.goto(`/${org}/plans`);
  const row = page.locator(".project-rows > li").filter({ hasText: "Dry decks" }).first();
  await expect(row).toContainText("At least 2 days late");
  await expect(row).toContainText("Target moved by 7 days");
  // One that has to wait is not called stuck.
  await expect(page.locator(".project-rows > li").filter({ hasText: "Warm cabins" })).toContainText("Comes later");
  await row.getByRole("link", { name: "Dry decks" }).click();
  const why = page.locator("section").filter({ has: page.getByRole("heading", { name: "Why it is late" }) });
  await expect(why).toContainText("At least 2 days late");
  await expect(why).toContainText("at first");
  await expect(why.locator(".target-moves > li")).toHaveCount(1);

  await why.getByRole("link", { name: "Choose what to leave out" }).click();
  await expect(page.getByRole("heading", { name: "Choose what to leave out" })).toBeVisible();
  // Someone works on the roof, so it stays.
  await expect(page.getByRole("checkbox", { name: "Mend the ferry roof" })).toBeDisabled();
  await page.getByRole("checkbox", { name: "Paint the ferry roof" }).check();
  await page.getByRole("checkbox", { name: "Hang the ferry flags" }).check();
  await page.getByRole("button", { name: "Leave out 2 tickets" }).click();
  await expect(page.getByRole("heading", { name: "Dry decks", level: 1 })).toBeVisible();
  const out = page.locator("details.folded").filter({ has: page.getByRole("heading", { name: "Left out" }) });
  await out.locator("summary").click();
  await expect(out.getByRole("listitem")).toHaveCount(2);
  expect((await boss.use("tickets_get", { ticket: flags })).ticket).toMatchObject({ category: "backlog", project: null });
  await out.getByRole("listitem").filter({ hasText: "Hang the ferry flags" }).getByRole("button", { name: /Take back/ }).click();
  await expect(out.getByRole("listitem")).toHaveCount(1);
  expect((await boss.use("tickets_get", { ticket: flags })).ticket).toMatchObject({ category: "not_started", project });

  // What others wait on cannot go alone, and the page says so before anyone presses.
  await helper.use("tickets_release", { ticket: roof, epoch: (await boss.use("tickets_get", { ticket: roof })).ticket.hold.epoch });
  await boss.use("projects_take_back", { project, tickets: [paint] });
  await page.goto(`/${org}/plans/p/${project}/less`);
  await page.getByRole("checkbox", { name: "Mend the ferry roof" }).check();
  await expect(page.getByText("Others wait on these")).toBeVisible();
  await expect(page.getByRole("button", { name: /^Leave out/ })).toHaveCount(0);
  await page.getByRole("button", { name: "Keep these too" }).click();
  await expect(page.getByText("Others wait on these")).toHaveCount(0);
  // Or the date moves, and the project keeps what it was.
  await page.getByRole("button", { name: "Move the target" }).click();
  await page.getByRole("dialog").getByLabel("Target date").fill(day(30));
  await page.getByRole("dialog").getByRole("button", { name: "Move the target" }).click();
  await expect(page.getByRole("heading", { name: "Dry decks", level: 1 })).toBeVisible();
  await expect(page.getByText(/days late/)).toHaveCount(0);
  await context.close();
});
