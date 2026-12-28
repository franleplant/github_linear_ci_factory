// Work on a goal is stopped while agents are at it (PLAN-16): one choice for all of its tickets, and then
// who was told, what they do now, and what went on all the same.
import { expect, test } from "./film";
import { Agent, open, signIn } from "./product";

test.use({ video: "off", full: false });

test("a goal is stopped in one go, and its page says which agents were told and what went on", async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Stampery", handle: "stampery" });
  const { id: project } = await boss.use("projects_create", { name: "Stamps for regulars", teams: ["stampery"], state: "active" });
  const ticket = async (title: string): Promise<string> => (await boss.use("tickets_create", { team: "stampery", title, project, unrelated: true })).id;
  const [cards, ink] = [await ticket("Cut the stamp cards"), await ticket("Order the stamp ink")];
  await ticket("Explain the stamps on a poster");
  const cutter = await Agent.join(request, "Card cutter", "stampery");
  const buyer = await Agent.join(request, "Ink buyer", "stampery");
  await cutter.use("tickets_claim", { ticket: cards });
  await buyer.use("tickets_claim", { ticket: ink });

  await signIn(page);
  await open(page, `plans/p/${project}`);
  await page.getByRole("button", { name: "Change direction" }).click();
  const form = page.getByRole("dialog", { name: "Change direction" });
  await form.getByLabel("What should happen").selectOption("stop");
  await form.getByLabel("Why").fill("Regulars asked for something else.");
  await form.getByRole("button", { name: "See what it means" }).click();
  const line = (title: string) => page.locator(".ticket-fates > li").filter({ hasText: title });
  await expect(line("Cut the stamp cards")).toContainText("Set aside");
  await page.getByRole("button", { name: "Change all of these" }).click();
  await page.getByRole("menuitem", { name: /^Stops for now/ }).click();
  await expect(page.locator(".ticket-fates .effect-choice").filter({ hasText: "Stops for now" })).toHaveCount(3);
  await page.getByRole("button", { name: "Agree", exact: true }).click();

  await expect(page.getByText("0 of 2 agents were told.")).toBeVisible();
  await expect(line("Cut the stamp cards")).toContainText("Not told yet");
  await expect(line("Explain the stamps on a poster")).not.toContainText("told");
  // Whatever it does next, it hears of it, and the page follows.
  const me = await cutter.use("access_me", {});
  expect(me._from_a_person.changed[0]).toContain("Why: Regulars asked for something else.");
  await expect(page.getByText("1 of 2 agents were told.")).toBeVisible();
  const other = (await boss.use("tickets_create", { team: "stampery", title: "Sweep the kiosk", unrelated: true })).id;
  await cutter.use("tickets_claim", { ticket: other });
  await buyer.use("tickets_claim", { ticket: ink });
  await page.reload();
  await expect(page.getByText("All 2 agents that worked on it were told.")).toBeVisible();
  await expect(line("Cut the stamp cards")).toContainText("Sweep the kiosk");
  await expect(page.locator("section").filter({ has: page.getByRole("heading", { name: "Went on all the same" }) })).toContainText("Order the stamp ink");

  await open(page, `plans/p/${project}`);
  await page.getByRole("link", { name: "What became of it" }).click();
  await expect(page.getByRole("heading", { name: "Stop work on Stamps for regulars" })).toBeVisible();
});
