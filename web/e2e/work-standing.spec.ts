import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { Agent, open, signIn } from "./product";

test("a person settles a kind of question in advance, within limits, and is asked about the rest", { tag: "@film" }, async ({ page, request }) => {
  const sam = Agent.owner(request);
  await sam.use("access_create_team", { handle: "shelf", name: "Shelf" });
  const { id: channel } = await sam.use("chat_create_channel", { name: "tidying", purpose: "Keeping the list of work short" });
  const conversation = `channel:${channel}`;
  // Each question is asked by a run of its own, which then does what the script says.
  const scripts = new Map<string, Line[]>();
  const mind = new Mind((turn, messages) => {
    const script = [...scripts].find(([task]) => JSON.stringify(messages).includes(task))?.[1] ?? [];
    return script[turn] ?? { uses: [["finish", { outcome: "done", summary: "I asked, and did what was decided." }]] };
  });
  const provider = await sam.use("providers_connect", { kind: "compatible", name: "Models for the shelf", address: await mind.start(), models: [{ name: "shelf-small", context: 100_000, output: 4000, costs: { input: 1, output: 5 } }] });
  const { agent: tidy } = await sam.use("agents_save", {
    text: `name = "Tidy"\nabout = "Finds tickets that are there twice"\nmodel = "shelf-small"\ninstructions = "Ask before you cancel anything."\ntools = ["tickets.cancel", "decisions.ask"]\nmay = { write = ["team:shelf", "${conversation}"] }\nlimits = { dollars = 1 }`,
  });
  const runs: string[] = [];
  const ask = async (question: string, titles: string[], then: string[] = []) => {
    const cancel = async (title: string) => ({ ticket: (await sam.use("tickets_create", { team: "shelf", title })).id as string, reason: "It is there twice" });
    const inputs = await Promise.all(titles.map(cancel));
    const more = await Promise.all(then.map(cancel));
    const options = [
      { label: "Cancel", consequence: "One of each stays", does: { operation: "tickets.cancel", inputs } },
      { label: "Leave", consequence: "Both stay" },
    ];
    const use = (operation: string, input: object): Line => ({ uses: [["use", { operation, input }]] });
    // A question is withdrawn when its run ends, so the run then waits for an answer to another one.
    const wait: Line = { uses: [["ask", { question: "Shall I look for more?", options: ["Yes", "No"].map((label) => ({ label, consequence: "" })) }]] };
    scripts.set(question, [use("decisions.ask", { conversation, question, options, recommended: 0 }), ...more.map((input) => use("tickets.cancel", input)), wait]);
    runs.push((await sam.use("agents_assign", { agent: tidy.id, task: question, place: "team:shelf" })).id);
    return more.map((m) => m.ticket);
  };
  await signIn(page);
  await open(page, `chat/c/${channel}`);
  const cards = page.getByRole("group", { name: "Decision" });
  await say(page, "Tidy is an agent that finds tickets that are there twice. It asks before it cancels one.");
  const twice = ["Oil the hinges", "Order more paper", "Mend the lamp"];
  for (const [i, title] of twice.entries()) {
    await ask(`Cancel the second “${title}”?`, [title]);
    const card = cards.nth(i);
    await expect(card).toContainText("Waits for an answer");
    // What it would touch comes from trying it, and not from what the agent says.
    await expect(card.getByRole("link", { name: new RegExp(title) }).first()).toBeVisible();
    if (i === 0) await say(page, "Under the option is what it would really touch. Plumbline tried it to find out, and kept nothing.");
    await card.getByRole("button", { name: /^Cancel/ }).click();
    await expect(card).toContainText("Decided: Cancel");
  }
  const third = cards.nth(2);
  await expect(third).toContainText("You said yes to this 3 times in a row");
  await third.scrollIntoViewIfNeeded();
  await say(page, "Sam said yes three times. Plumbline offers to settle this kind of question in advance.");
  await page.screenshot({ path: "../evidence-out/standing-offer.png" });
  await third.getByRole("button", { name: "Say yes from now on" }).click();
  const form = page.getByRole("dialog");
  await expect(form).toContainText("Shelf");
  await form.getByLabel("At most, for each run").fill("2");
  await form.getByLabel("Why").fill("Nobody misses the second of two");
  await say(page, "The limits come from what Sam agreed to so far: this action, this team, so many at once, for a month.");
  await page.screenshot({ path: "../evidence-out/standing-form.png" });
  await form.getByRole("button", { name: "Set a standing answer" }).click();
  await expect(form).toBeHidden();
  await expect(third).not.toContainText("times in a row");

  const more = await ask("Cancel the second “Wash the windows”?", ["Wash the windows"], ["Water the plants", "Wind the clock", "Feed the cat"]);
  await expect(cards.nth(3)).toContainText("Settled in advance by Sam");
  await cards.nth(3).scrollIntoViewIfNeeded();
  await say(page, "The next question is answered at once. Nobody was asked, and it says whose answer that was.");
  // That run went on to cancel three others. It may do two things in all, whatever it asked about.
  const closed = async (ticket: string) => (await sam.use("tickets_get", { ticket })).ticket.closed_at != null;
  await expect.poll(() => mind.heard.some((h) => JSON.stringify(h.messages).includes("This goes beyond that"))).toBe(true);
  expect(await Promise.all(more.map(closed))).toEqual([true, true, false]);
  await ask("Cancel these three as well?", ["Sort the books", "Dust the shelves", "Label the boxes"]);
  await expect(cards.nth(4)).toContainText("Waits for an answer");
  await cards.nth(4).scrollIntoViewIfNeeded();
  await say(page, "Three at once is more than Sam allowed, so this one goes to a person.");
  await page.screenshot({ path: "../evidence-out/standing-used.png" });

  // What a person asks again is never settled in advance.
  await cards.nth(3).getByRole("button", { name: "Ask again" }).click();
  await page.getByRole("dialog", { name: "Ask again" }).getByRole("button", { name: "Ask", exact: true }).click();
  await expect(cards.nth(5)).toContainText("Waits for an answer");
  await say(page, "Sam can ask any of them again. Then a person decides, and never the standing answer.");

  await cards.nth(3).getByRole("link", { name: "Standing answers" }).click();
  const main = page.getByRole("main");
  await expect(main.getByRole("heading", { name: "Cancel ticket" })).toBeVisible();
  await expect(main).toContainText("Nobody misses the second of two");
  await say(page, "All of them are in one list, with how often each was used.");
  await look(page);
  await page.screenshot({ path: "../evidence-out/standing-list.png" });
  await main.getByRole("link", { name: "1 time" }).click();
  await expect(main).toContainText("Cancel the second “Wash the windows”?");
  await expect(main).not.toContainText("Mend the lamp");
  await say(page, "And every question that it settled can be looked up.");
  await main.getByRole("link", { name: "Standing answers", exact: true }).first().click();
  await main.getByRole("button", { name: "End it" }).click();
  await page.getByRole("dialog").getByLabel("Why").fill("I want to see these again");
  await page.getByRole("dialog").getByRole("button", { name: "End it" }).click();
  await expect(main).toContainText("Every question goes to a person");
  await ask("Cancel the second “Fold the maps”?", ["Fold the maps"]);
  await open(page, `chat/c/${channel}`);
  await expect(cards.nth(6)).toContainText("Waits for an answer");
  for (const run of runs) await sam.use("runs_cancel", { run });
  await sam.use("providers_disconnect", { provider: provider.id });
  mind.stop();
});
