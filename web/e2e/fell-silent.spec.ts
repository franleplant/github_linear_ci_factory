import { expect, test } from "./film";
import { member } from "./person";
import { Agent, open } from "./product";

test.use({ video: "off", full: false });

test("an agent that dropped its ticket without a word is not called free, and the ticket says who had it", async ({ request, browser }) => {
  test.setTimeout(150_000);
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { handle: "juniper-yard", name: "Juniper yard" });
  const person = await member(browser, "Juno Juniper");
  await boss.use("access_give", { place: "team:juniper-yard", to: { member: person.id }, level: "manage" });
  const join = async (name: string) => {
    const a = await Agent.join(request, name, "juniper-yard");
    await boss.use("access_add_to_team", { team: "juniper-yard", member: a.id });
    return a;
  };
  const berry = await join("Juniper berry");
  const twig = await join("Juniper twig");
  const add = async (title: string) => (await boss.use("tickets_create", { team: "juniper-yard", title, unrelated: true })).id as string;
  const dry = await add("Dry the juniper");
  await add("Press the juniper");
  // The shortest hold there is. Nothing more comes from the agent.
  await berry.use("tickets_claim", { ticket: dry, minutes: 1 });

  const context = await browser.newContext({ baseURL: process.env.E2E_URL! });
  await context.addCookies(person.cookies);
  const page = await context.newPage();
  await open(page, `tickets/t/${dry}`);
  // The page says it by itself once the hold has run out.
  await expect(page.getByText(/Juniper berry.*had this and last did something for it/)).toBeVisible({ timeout: 90_000 });

  // So does the list, where it would look like one that nobody has begun.
  await open(page, "tickets?team=juniper-yard");
  const line = (title: string) => page.getByRole("listitem").filter({ has: page.getByRole("link", { name: title, exact: true }) });
  await expect(line("Dry the juniper")).toContainText("Juniper berry stopped");
  await expect(line("Press the juniper")).not.toContainText("stopped");

  await open(page, "agents");
  const more = page.getByRole("button", { name: /^Show \d+ more teams?$/ });
  const list = page.getByRole("list", { name: "Free for work" });
  await expect(list).toBeVisible();
  if (await more.isVisible()) await more.click();
  const row = list.getByRole("listitem").filter({ has: page.getByRole("link", { name: "Juniper yard", exact: true }) });
  await expect(row).toContainText("2 tickets are ready. Agents stopped at 1 of them");
  await expect(row).toContainText("1 agent");

  await open(page, `agents/a/${berry.id}`);
  await expect(page.getByRole("list", { name: "What it is doing now" })).toContainText("Dry the juniper");
  await expect(page.getByRole("button", { name: "Give it the next one" })).toHaveCount(0);

  // Once someone else has it, that is what the page says.
  await twig.use("tickets_claim", { ticket: dry });
  await open(page, `tickets/t/${dry}`);
  await expect(page.getByText(/had this and last did/)).toHaveCount(0);
  await context.close();
});
