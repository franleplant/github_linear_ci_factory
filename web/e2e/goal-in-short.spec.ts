import { expect, test } from "./film";
import { member } from "./person";
import { Agent, open } from "./product";

test.use({ video: "off", full: false });

test("the page of a goal says who can go on with it, and keeps a long list of tickets behind one line", async ({ request, browser }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { handle: "garnet-yard", name: "Garnet yard" });
  const person = await member(browser, "Gale Garnet");
  await boss.use("access_give", { place: "team:garnet-yard", to: { member: person.id }, level: "manage" });
  const goal = (await boss.use("projects_create", { name: "Garnets in every window", teams: ["garnet-yard"], lead: person.id })).id as string;
  const tickets: string[] = [];
  for (const title of ["Cut the garnets", "Set the garnets", "Clean the windows", "Count the windows", "Print the prices", "Hang the lamps", "Invite the guild"])
    tickets.push((await boss.use("tickets_create", { team: "garnet-yard", title, project: goal, unrelated: true })).id);
  const cutter = await Agent.join(request, "Garnet cutter", "garnet-yard");
  const setter = await Agent.join(request, "Garnet setter", "garnet-yard");
  await setter.use("tickets_claim", { ticket: tickets[1] });
  await cutter.use("tickets_claim", { ticket: tickets[0] });
  const about = `ticket:${tickets[0]}`;
  await cutter.use("decisions_ask", { conversation: about, about: [about], question: "Round or square?", options: [{ label: "Round" }, { label: "Square" }], ask: [person.id] });

  const polisher = await Agent.join(request, "Garnet polisher", "garnet-yard");
  // One was given a ticket, says why it goes no further, and gives it back.
  const buffer = await Agent.join(request, "Garnet buffer", "garnet-yard");
  await boss.use("tickets_give", { ticket: tickets[2], agent: buffer.id });
  const { epoch } = (await buffer.use("tickets_claim", { ticket: tickets[2] })).hold;
  await buffer.use("tickets_note", { ticket: tickets[2], epoch, findings: "The ladder is too short." });
  await buffer.use("tickets_release", { ticket: tickets[2], epoch });

  const context = await browser.newContext({ baseURL: process.env.E2E_URL! });
  await context.addCookies(person.cookies);
  const page = await context.newPage();
  await open(page, `plans/p/${goal}`);
  const works = page.getByText("Working on it", { exact: true }).locator("..");
  await expect(works).toContainText("Garnet setter");
  // Whoever waits for an answer cannot go on.
  await expect(works).not.toContainText("Garnet cutter");
  await expect(page.getByText("1 ticket waits for your answer or review.")).toBeVisible();

  // How they stand first, and each of them a press away.
  const list = page.getByRole("list", { name: "Open tickets" });
  await expect(list).toBeHidden();
  await page.getByText("2 in progress and 5 not started").click();
  await expect(list.getByRole("link", { name: "Invite the guild" })).toBeVisible();

  // Whoever is free gets one of them in one step. The others have theirs.
  await page.getByRole("button", { name: "Give out tickets" }).click();
  const giving = page.getByRole("dialog", { name: "Give out tickets" });
  await expect(giving.getByRole("listitem")).toHaveCount(2);
  const windows = giving.getByRole("listitem").filter({ hasText: "Clean the windows" });
  await expect(windows.locator("label")).toContainText("Garnet polisher");
  await expect(windows).toContainText("stopped at it: The ladder is too short.");
  await expect(giving.getByText("3 more tickets stay as they are")).toBeVisible();
  await expect(giving.getByText("Then go on with the next ones")).toHaveCount(0);
  await giving.getByRole("button", { name: "Give out", exact: true }).click();
  await expect(page.getByText("2 tickets given out")).toBeVisible();
  const all = await boss.use("projects_tickets", { project: goal });
  expect(all.find((x: { id: string }) => x.id === tickets[2]).assignee).toBe(polisher.id);
  // Nobody is free any more.
  await expect(page.getByRole("button", { name: "Give out tickets" })).toHaveCount(0);

  // Nothing was said or written down yet, which is no part of the page. The way to do it is.
  await expect(page.getByRole("heading", { name: "Updates" })).toHaveCount(0);
  await expect(page.getByRole("heading", { name: "Documents" })).toHaveCount(0);
  await page.getByRole("button", { name: "Details" }).click();
  await page.getByRole("button", { name: "Post update" }).click();
  await page.getByRole("textbox", { name: "What to know" }).fill("The guild comes on Friday.");
  await page.getByRole("button", { name: "Post", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Updates" })).toBeVisible();
  await context.close();
});
