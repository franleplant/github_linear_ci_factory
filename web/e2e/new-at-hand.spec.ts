// The first hour of someone who writes no code, in a team where agents do most of the work: from the
// email to a small thing asked of an agent.
import { expect, test } from "./film";
import { Keys, codeFor, mail, member } from "./person";
import { Agent, open, org } from "./product";

test.use({ video: "off", full: false });

const WORK = ["Print the lunch menu", "Count the oysters", "Answer the letters", "Order new napkins", "Check the ferry times", "Write the winter page"];

test("someone new is in with four presses, and hands an agent something to do", async ({ request, browser }) => {
  test.setTimeout(120_000);
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { handle: "oysterbar", name: "Oyster Bar" });
  const lead = await member(browser, "Philippa Dunmore");
  await boss.use("access_give", { place: "team:oysterbar", to: { member: lead.id }, level: "manage" });
  await boss.use("access_add_to_team", { team: "oysterbar", member: lead.id });
  for (const [i, title] of WORK.entries()) {
    const agent = await Agent.at(request, `Oyster agent ${i + 1}`, "team:oysterbar");
    await boss.use("access_set_sponsor", { agent: agent.id, sponsor: { member: lead.id } });
    await boss.use("access_add_to_team", { team: "oysterbar", member: agent.id });
    const made = await boss.use("tickets_create", { team: "oysterbar", title, unrelated: true });
    await agent.use("tickets_claim", { ticket: made.id });
  }

  const email = "ines+bar@oyster.example";
  await boss.use("access_invite", { email, place: "team:oysterbar", level: "write" });
  const link = /http\S+\/join\/\S+/.exec((await mail(email, /invited you/)).body)?.[0] ?? "";
  // The address is where only the page reads it.
  expect(new URL(link).pathname).not.toContain("ines");
  const theirs = await browser.newContext({ baseURL: process.env.E2E_URL ?? "" });
  const page = await theirs.newPage();
  await Keys.on(page);
  await page.goto(link);
  await expect(page.getByRole("heading", { name: `You are invited to ${org}` })).toBeVisible();
  await expect(page.getByLabel("Email address")).toHaveValue(email);
  await page.screenshot({ path: "../evidence-out/new-invited.png" });
  await page.getByRole("button", { name: "Send me a code" }).click();
  await page.getByLabel("Code from the email").fill(await codeFor(email));
  await page.getByRole("button", { name: "Continue" }).click();
  await page.getByLabel("Name").fill("Ines Calder");
  await page.getByRole("button", { name: "Create a passkey" }).click();
  await page.getByRole("button", { name: "I have kept it" }).click();

  // They are in, and it says who works here and whom to ask.
  await expect(page.getByText(/^Welcome to /)).toBeVisible();
  const welcome = page.locator(".home-welcome");
  await expect(welcome).toContainText("with 2 other people and 6 agents");
  await expect(welcome).toContainText("Philippa Dunmore answers for what the agents do.");
  await page.screenshot({ path: "../evidence-out/new-welcome.png" });

  // What the agents do is on the page of the team, before anyone opens one.
  await page.getByRole("link", { name: "See what agents do" }).click();
  await expect(page.getByRole("heading", { name: "Oyster Bar", level: 1 })).toBeVisible();
  await expect(page.getByRole("list", { name: "What its agents do" }).getByRole("listitem")).toHaveCount(WORK.length);
  await expect(page.getByRole("list", { name: "In the team" }).getByRole("listitem")).toHaveCount(3);
  await expect(page.getByRole("heading", { name: "Agents in the team" })).toBeVisible();
  await expect(page.getByRole("list", { name: "Agents in the team" })).toBeHidden();
  await expect(page.getByRole("list", { name: "Given access" })).toBeHidden();
  await page.screenshot({ path: "../evidence-out/new-team.png", fullPage: true });

  await open(page, "home");
  await page.getByRole("button", { name: "Ask for something" }).click();
  const form = page.getByRole("dialog", { name: "Ask for something" });
  await form.getByLabel("What do you need?").fill("Put the opening hours on the door");
  // No more than what is needed to begin.
  await expect(form.getByLabel("Acceptance criteria")).toBeHidden();
  await form.getByLabel("Assign to").fill("Oyster agent 3");
  await page.getByRole("option", { name: "Oyster agent 3" }).click();
  await form.getByRole("button", { name: "Create ticket" }).click();
  await expect(page.getByRole("heading", { name: "Put the opening hours on the door", level: 1 })).toBeVisible();
  await expect(page.getByText("Oyster agent 3").first()).toBeVisible();

  // Whoever is signed in already is asked before they join, and what is not theirs says so.
  const other = "someone.else@oyster.example";
  await boss.use("access_remove_member", { member: (await (await page.request.post(`/api/v1/${org}/access.me`, { data: {} })).json()).output.id });
  await boss.use("access_invite", { email: other });
  await page.goto(/http\S+\/join\/\S+/.exec((await mail(other, /invited you/)).body)?.[0] ?? "");
  const join = page.getByRole("button", { name: `Join ${org}` });
  await expect(join).toBeVisible();
  await join.click();
  await expect(page.getByRole("alert")).toBeVisible();
  await theirs.close();
});
