import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { Agent, open, signIn } from "./product";

const task = "Find out what we should do with the reports from before 2024, and do it.";
const script: Line[] = [
  { thought: "Some of these are ten years old.", uses: [["plan", { milestones: [{ text: "Look at the old reports", done: true }, { text: "Ask what to do with them", done: false }, { text: "Do it", done: false }] }]] },
  {
    thought: "Deleting them cannot be taken back, so a person should decide.",
    uses: [
      [
        "ask",
        {
          question: "What should happen to the 214 reports from before 2024? Nobody opened one this year.",
          options: [
            { label: "Keep them in the archive", consequence: "They no longer show up in lists, and can still be found." },
            { label: "Delete them", consequence: "They are gone for good.", approves: true },
          ],
          recommended: 0,
          hours: 24,
          on_silence: "stop",
        },
      ],
    ],
  },
  { uses: [["use", { operation: "tickets.create", input: { team: "archive", title: "Move the reports from before 2024 to the archive" } }]] },
  { uses: [["finish", { outcome: "done", summary: "You decided to keep the old reports, so I opened a ticket to move them to the archive. I deleted nothing." }]] },
];

test("an agent asks a person before something that cannot be undone, waits, and does what they decided", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { handle: "archive", name: "Archive" });
  const mind = new Mind((turn) => script[Math.min(turn, script.length - 1)] as Line, 200);
  let provider: { id: string } | undefined;
  try {
    provider = await owner.use("providers_connect", { kind: "compatible", name: "Models for the archive", address: await mind.start(), models: [{ name: "archive-large", context: 100_000, output: 4000, costs: { input: 3, output: 15 } }] });
    const { agent } = await owner.use("agents_save", {
      text: 'name = "Archivist"\nabout = "Keeps old reports in order"\nmodel = "archive-large"\ninstructions = "Never delete on your own."\ntools = ["tickets.create"]\nmay = { write = ["team:archive"] }\nlimits = { dollars = 1 }',
    });
    await signIn(page);
    await open(page, `agents/a/${agent.id}`);
    await say(page, "This agent keeps old reports in order. Sam gives it a task.");
    await page.getByRole("button", { name: "Assign a task" }).click();
    const form = page.getByRole("dialog");
    await form.getByLabel("What should it do?").fill(task);
    await form.getByLabel("For").selectOption({ label: "Archive" });
    await look(page);
    await form.getByRole("button", { name: "Start" }).click();

    const question = page.getByRole("group", { name: "Decision" });
    await expect(question).toContainText("Waits for an answer", { timeout: 30_000 });
    await expect(question).toContainText("What should happen to the 214 reports");
    await question.scrollIntoViewIfNeeded();
    await say(page, "It found something that cannot be undone, so it stopped and asked. It says what each option leads to, and which it would take.");
    await expect(question).toContainText("If nobody answers in time, what waits for it stops.");
    await page.screenshot({ path: "../evidence-out/asks.png", fullPage: true });
    expect(mind.heard).toHaveLength(2);
    await say(page, "While it waits, it costs nothing. If nobody answers in a day, it stops. No answer never means yes.");
    await question.getByRole("textbox", { name: "Why, if it helps" }).fill("We may need them for an audit");
    await question.getByRole("button", { name: /Keep them in the archive/ }).click();
    await expect(question).toContainText("Decided: Keep them in the archive");

    await expect(page.getByText("You decided to keep the old reports", { exact: false }).first()).toBeVisible({ timeout: 30_000 });
    await say(page, "It goes on at once with what Sam decided, and reports what it did and what it left alone.");
    await page.screenshot({ path: "../evidence-out/asked.png", fullPage: true });
    const told = JSON.stringify(mind.heard.at(-1)?.messages);
    expect(told).toContain("The answer to your question is: Keep them in the archive. They added: We may need them for an audit");
    const { items } = await owner.use("tickets_list", { team: "archive" });
    expect(items).toHaveLength(1);
  } finally {
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});
