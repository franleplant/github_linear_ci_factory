// J11: one person comes back to a day's work of three hundred agents and steers them. It goes on where
// day.spec.ts ended, in the same company, with scripts/day.sh.
import { readFileSync } from "node:fs";
import { expect, say, test } from "../film";
import { Agent, open, signIn } from "../product";
import type { Answers } from "./answers";

test("J11: one person steers many agents", { tag: "@film" }, async ({ page, request }) => {
  const day = JSON.parse(readFileSync(process.env.DAY_ANSWERS ?? "../evidence-out/day.json", "utf8")) as Answers;
  const boss = Agent.owner(request);
  await signIn(page);
  await say(page, `Sam comes back to work. Meanwhile, ${day.agents} agents went on with ${day.goals.length} goals.`);

  await page.getByRole("link", { name: "Since you were away" }).click();
  await expect(page.getByRole("list", { name: "How your goals moved" }).getByRole("listitem").first()).toBeVisible();
  await say(page, "One screen says what changed: what waits, what was decided without Sam, how the goals moved, and what merged with no person involved.");
  await expect(page.getByRole("list", { name: "Decided without you" }).getByRole("listitem").first()).toContainText("The smaller one");
  await page.getByRole("heading", { name: "Spent" }).scrollIntoViewIfNeeded();
  await say(page, "And what the agents cost that Plumbline runs itself.");
  await page.screenshot({ path: "../evidence-out/monday-away.png" });

  await page.getByRole("navigation", { name: "Main screens" }).filter({ visible: true }).getByRole("link", { name: "Now" }).click();
  const n = day.question.askers.length;
  const asked = page.locator(".home-row").filter({ hasText: `${n} ask the same` });
  await asked.getByRole("link").first().click();
  const askers = page.getByRole("group", { name: "Who asks this" });
  await expect(askers.getByRole("listitem")).toHaveCount(n);
  await say(page, "Six agents ask the same thing. It is here once, with everyone who asks and what each will do then.");
  await page.screenshot({ path: "../evidence-out/monday-question.png" });
  await page.locator(".home-do .button").first().click();
  await expect(asked).toHaveCount(0);
  const left = (await boss.use("decisions_list", {})).items as { question: string; state: string }[];
  expect(left.filter((d) => d.question === day.question.text && d.state === "open")).toEqual([]);
  await say(page, "One answer, and all six go on.");

  const goal = "Pay in under two seconds";
  const id = day.goals.find((g) => g.name === goal)?.id;
  await open(page, `plans/p/${id}`);
  await say(page, "One of the goals was a little off. Sam changes it in one sentence.");
  await page.getByRole("button", { name: "Change direction" }).click();
  const form = page.getByRole("dialog", { name: "Change direction" });
  await form.getByLabel("What the goal becomes").fill("Someone who presses Pay sees the receipt within two seconds, in the app. The web shop stays as it is.");
  await form.getByLabel("Why").fill("Nine of ten orders come from the app.");
  await form.getByRole("button", { name: "See what it means" }).click();
  await expect(page.getByText("Nothing has changed yet")).toBeVisible();
  const line = (title: string) => page.locator(".ticket-fates > li").filter({ hasText: title });
  await say(page, "Nothing has changed yet. Sam sees all work on this goal, and who does it.");
  await line("Shrink the pictures on the payment page").getByRole("button").click();
  await page.getByRole("menuitem", { name: /^Cancelled/ }).click();
  await expect(line("Shrink the pictures on the payment page")).toContainText("Cancelled");
  await line("Show a sum while the total is worked out").getByRole("button").click();
  await page.getByRole("menuitem", { name: /^Asks for something else/ }).click();
  const words = page.getByRole("dialog", { name: "Change what the ticket asks for" });
  await words.getByLabel("Title").fill("Show a sum in the app while the total is worked out");
  await words.getByRole("button", { name: "Use this" }).click();
  await expect(line("Show a sum while the total is worked out")).toContainText("becomes");
  await say(page, "One ticket stops, one asks for something else, and the others go on.");
  await page.screenshot({ path: "../evidence-out/monday-direction.png" });
  await page.getByRole("button", { name: "Agree", exact: true }).click();
  await expect(line("Shrink the pictures on the payment page")).toContainText("Was cancelled");
  await say(page, "Sam agrees. The agents are told what changed, and why.");
});
