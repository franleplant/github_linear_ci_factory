import { expect, look, say, test } from "./film";
import { Agent, goTo, signIn } from "./product";

test("one list shows every agent, also those that work elsewhere, and what each is doing", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  const me = (await boss.use("access_me", {})).id;
  await boss.use("access_create_team", { name: "Mill", handle: "mill", visibility: "organization" }).catch(() => undefined);
  const grinder = await Agent.join(request, "Grinder", "mill");
  const baker = await Agent.join(request, "Baker", "mill");
  const newcomer = await Agent.join(request, "Newcomer", "mill");
  await boss.use("access_set_profile", { member: (await grinder.use("access_me", {})).id, about: "Keeps the stones sharp" });
  const add = async (title: string) => (await boss.use("tickets_create", { team: "mill", title })).id as string;
  const stone = await add("Turn the upper stone");
  const flour = await add("Choose a finer flour");

  await signIn(page);
  await say(page, "Sam answers for a few agents. They run on other computers, and not in Plumbline.");
  await goTo(page, "Agents");
  await page.getByRole("navigation", { name: "Which part" }).getByRole("link", { name: "Agents", exact: true }).click();
  const row = (name: string) => page.locator(".roster > .row").filter({ has: page.getByRole("link", { name, exact: true }) });
  await expect(page.locator(".roster-group").filter({ has: page.getByRole("heading", { name: /^Nothing on record/ }) })).toContainText("Newcomer");
  await say(page, "Nothing that Newcomer did is recorded yet. The page says that, and not that it does nothing.");

  await grinder.use("tickets_claim", { ticket: stone });
  await expect(row("Grinder")).toContainText("Turn the upper stone");
  await expect(page.getByRole("list", { name: "At work" }).getByRole("listitem").filter({ hasText: "Grinder" })).toBeVisible();
  await say(page, "Grinder takes a ticket, and is at work at once.");
  const options = [
    { label: "Fine", consequence: "It costs more." },
    { label: "Coarse", consequence: "The bread is darker." },
  ];
  await baker.use("decisions_ask", { conversation: `ticket:${flour}`, question: "Which flour should I buy?", options, ask: [me] });
  await expect(row("Baker")).toContainText("Which flour should I buy?");
  await expect(page.getByRole("list", { name: "Waiting" }).getByRole("listitem").filter({ hasText: "Baker" })).toBeVisible();
  await look(page);
  await say(page, "Baker asks something and cannot go on. What it waits for is one click away.");
  await page.screenshot({ path: "../evidence-out/roster.png" });

  await page.getByRole("searchbox", { name: "Find an agent" }).fill("stones");
  await expect(page.locator(".roster > .row")).toHaveCount(1);
  await say(page, "Agents are found by what they are for, too.");
  await page.getByRole("searchbox", { name: "Find an agent" }).fill("");
  await page.getByLabel("Group by").selectOption({ label: "Who answers for them" });
  // Among many agents the groups are closed at first.
  const sams = page.locator(".roster-group").filter({ has: page.getByRole("heading", { name: /^Sam/ }) });
  if ((await sams.getAttribute("open")) === null) await sams.locator("summary").first().click();
  await expect(page.getByRole("list", { name: /^Sam/ }).getByRole("listitem").filter({ hasText: "Newcomer" })).toBeVisible();
  await say(page, "And they can be grouped by who answers for them.");
  await newcomer.use("tickets_create", { team: "mill", title: "Sweep the floor" });
  await expect(row("Newcomer")).toContainText("At work");

  await say(page, "Baker is not needed any more. Before it goes, Sam sees what it leaves behind.");
  await baker.use("tickets_claim", { ticket: flour });
  await page.getByRole("link", { name: "Baker", exact: true }).click();
  await page.getByRole("button", { name: "Retire agent" }).click();
  const dialog = page.getByRole("dialog", { name: "Retire agent" });
  await expect(dialog.getByRole("list", { name: "What it has open" })).toContainText("Choose a finer flour");
  await dialog.getByLabel("Who takes over").selectOption({ label: "Grinder, an agent" });
  await dialog.getByLabel("Why").fill("Grinder can bake too");
  await look(page);
  await page.screenshot({ path: "../evidence-out/retire.png" });
  await dialog.getByRole("button", { name: "Retire agent" }).click();
  await expect(page.locator(".band").getByText("Retired", { exact: true })).toBeVisible();
  await expect(page.getByText("Grinder can bake too").first()).toBeVisible();
  await expect(page.getByRole("button", { name: "Retire agent" })).toHaveCount(0);
  await say(page, "Its access ended at once. What it did stays here, under its name.");
  const left = (await boss.use("tickets_get", { ticket: flour })).ticket;
  expect([left.assignee, left.hold]).toEqual([(await grinder.use("access_me", {})).id, null]);
  await page.screenshot({ path: "../evidence-out/retired.png" });
});
