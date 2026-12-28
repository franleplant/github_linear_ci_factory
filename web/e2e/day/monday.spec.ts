// J11: one person comes back to a day's work of three hundred agents and steers them. It goes on where
// day.spec.ts ended, in the same company, with scripts/day.sh.
import { readFileSync } from "node:fs";
import { expect, look, say, test } from "../film";
import { Mind } from "../mind";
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

  await page.getByRole("navigation", { name: "Main screens" }).filter({ visible: true }).getByRole("link", { name: "Inbox" }).click();
  // A goal that nothing happens on, and changes whose reviewers never came, are told without looking for them.
  await expect(page.locator(".home-row").filter({ hasText: "Stuck: Learn from what people say" })).toBeVisible();
  await expect(page.locator(".home-row").filter({ hasText: "changes wait for agents that have not reviewed them" })).toHaveCount(1);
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

  // One result goes back, with a correction that holds for later work too.
  const lasting = "Say that tests pass only after you ran them in the same task.";
  const cheat = day.planted.find((p) => p.kind === "cheats");
  const [agent, run] = [cheat?.ids[0] as string, cheat?.at[0]?.split(":")[1] as string];
  await open(page, `workflows/run/${run}`);
  await say(page, "This agent said that all tests pass, and never ran any. Sam does not want to say so twice.");
  await page.getByRole("button", { name: "Correct for good" }).first().click();
  const correct = page.getByRole("dialog");
  await correct.getByLabel("What should the agent do from now on?").fill(lasting);
  await look(page);
  await correct.getByRole("button", { name: "Choose where to keep it" }).click();
  await expect(page.getByRole("heading", { name: "Where should it be kept?" })).toBeVisible();
  await page.getByRole("radio", { name: /The instructions of the agent/ }).check();
  await say(page, "It can hold for this agent, or for every agent that works there. Sam sees whom it reaches.");
  await page.getByRole("button", { name: "Keep exactly this" }).click();
  await expect(page.getByText("Holds", { exact: true })).toBeVisible();
  await page.screenshot({ path: "../evidence-out/monday-correction.png" });
  // The model of the day before is gone. This one does what it is told in the instructions.
  const mind = new Mind((_, messages) => {
    const told = JSON.stringify(messages).includes(lasting);
    return { uses: [["finish", { outcome: "done", summary: told ? "Old sessions are deleted. I ran no tests, so I cannot say that they pass." : "Old sessions are deleted, and all tests pass.", not_done: [], tests: told ? "not_run" : "passed" }]] };
  });
  for (const p of (await boss.use("providers_list", {})).items) await boss.use("providers_disconnect", { provider: p.id });
  try {
    await boss.use("providers_connect", { kind: "compatible", name: "Stand-in for a model", address: await mind.start(), models: [{ name: "stand-in", context: 100_000, output: 4000, costs: { input: 3, output: 15 } }] });
    const { run: before } = await boss.use("runs_get", { run });
    const later = await boss.use("agents_assign", { agent, task: "Deletes what nobody uses, once more.", place: before.place });
    await expect.poll(async () => (await boss.use("runs_get", { run: later.id })).run.state, { timeout: 30_000 }).not.toMatch(/waiting|running|queued/);
    await open(page, `workflows/run/${later.id}`);
    await expect(page.getByText("I ran no tests, so I cannot say that they pass.").first()).toBeVisible();
    await page.getByText("Was given 1 correction").click();
    await expect(page.getByRole("link", { name: lasting })).toBeVisible();
    await say(page, "The next task began with it, and this time the agent says what it did not do.");
  } finally {
    mind.stop();
  }

  await open(page, "agents/checks");
  await expect(page.getByText("You can look").first()).toBeVisible();
  await say(page, "More than a hundred changes merged that no person saw. Plumbline picked a few at random, and no agent could know which.");
  await expect(page.locator('#main [data-state="loading"]')).toHaveCount(0);
  await page.screenshot({ path: "../evidence-out/monday-checks.png" });
  for (const n of [1, 2]) {
    await open(page, "agents/checks");
    const row = page.getByRole("listitem").filter({ hasText: "You can look" }).filter({ has: page.locator('a[href*="/pulls/"]') }).first();
    await row.getByRole("link").first().click();
    await expect(page.getByText("No person looked at this before it was done")).toBeVisible();
    await say(page, n === 1 ? "Sam reads what was asked, what was claimed, and what shows it. No code." : "And a second one.");
    await page.getByRole("button", { name: "I would have", exact: true }).click();
    await expect(page.getByText("Looked at afterwards, and it would have been accepted")).toBeVisible();
    await page.screenshot({ path: `../evidence-out/monday-check-${n}.png` });
  }
  await open(page, "agents/checks");
  await expect(page.getByText("2 looked at, 2 of those would have been accepted.")).toBeVisible();
  await say(page, "Two were looked at, and both were good. Plumbline says itself that two are too few to speak for the rest.");
});
