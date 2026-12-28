import { expect, test } from "./film";
import { Code } from "./machine";
import { member } from "./person";
import { Agent, asSam, open } from "./product";

test.use({ video: "off", full: false });

test("the main screens say each thing once, and what few need is one press away", async ({ browser, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { handle: "chandlery", name: "Chandlery" });
  const code = await Code.create(boss, "chandlery-goods", { "wick.md": "Short\n" });
  const place = `repo:${code.id}`;
  const ines = await member(browser, "Ines Wickham");
  for (const to of [place, "team:chandlery"]) await asSam(request, "access_give", { place: to, to: { member: ines.id }, level: "manage" });
  const trimmer = await Agent.at(request, "Taper dipper", place);
  await asSam(request, "access_give", { place: "team:chandlery", to: { member: trimmer.id }, level: "write" });
  await asSam(request, "access_set_sponsor", { agent: trimmer.id, sponsor: { member: ines.id } });
  const goal = (await boss.use("projects_create", { name: "Burn until morning", goal: "A lantern burns all night.", teams: ["chandlery"] })).id;
  const ticket = (await boss.use("tickets_create", { team: "chandlery", title: "Let the candle last", project: goal })).id;
  await trimmer.use("tickets_claim", { ticket });
  code.push("longer", { "wick.md": "Long\n" }, "A longer wick");
  const { pull } = await trimmer.use("pulls_create", { repo: code.id, branch: "longer", title: "Let the candle last", description: "It is twice as long.", unsure: {}, closes: [ticket] });

  const context = await browser.newContext();
  await context.addCookies(ines.cookies);
  const page = await context.newPage();

  // A pull request: nothing critical is no line of its own, and that it claims nothing is said once.
  await open(page, `pulls/${pull.id}`);
  await expect(page.getByText("This change makes no claims, so nothing says what it should do or whether it does.")).toBeVisible();
  await expect(page.getByText("This change says nothing about what should hold.")).toHaveCount(0);
  await expect(page.getByRole("heading", { name: "Critical code" })).toBeHidden();
  await page.getByRole("heading", { name: "Everything else" }).click();
  await expect(page.getByRole("heading", { name: "Critical code" })).toBeVisible();

  // A ticket without a description does not say that it has none.
  await open(page, `tickets/t/${ticket}`);
  await expect(page.getByRole("heading", { name: "Discussion" })).toBeVisible();
  await expect(page.getByText("No description.")).toHaveCount(0);

  // A goal: how far it is, and what that is made of after a press.
  await open(page, `plans/p/${goal}`);
  await expect(page.getByText("0 percent of the work can be shown to be done")).toBeVisible();
  await expect(page.getByText("0 of 1 tickets done")).toBeHidden();
  await page.getByText("0 percent of the work can be shown to be done").click();
  await expect(page.getByText("0 of 1 tickets done")).toBeVisible();

  // Many agents: the groups say how many they hold. Looking for one shows it without opening anything.
  await page.route("**/fleet.roster", async (route) => {
    const response = await route.fetch();
    const body = await response.json();
    const one = body.output.agents.find((a: { member: { id: string } }) => a.member.id === trimmer.id);
    const more = Array.from({ length: 40 }, (_, i) => ({ ...one, member: { ...one.member, id: `${one.member.id}${i}`, name: `Glass blower ${i}` } }));
    await route.fulfill({ response, json: { ...body, output: { ...body.output, agents: [one, ...more] } } });
  });
  await open(page, "agents/all");
  await expect(page.getByRole("heading", { name: "At work 41" })).toBeVisible();
  const row = page.locator(".roster > .row").filter({ hasText: "Taper dipper" });
  await expect(row).toBeHidden();
  await page.getByRole("searchbox", { name: "Find an agent" }).fill("dipper");
  await expect(row).toBeVisible();
  // Its ticket and the pull request that closes it are one piece of work.
  await expect(row).toContainText("Let the candle last");
  await expect(row).not.toContainText("more");
  await context.close();
});
