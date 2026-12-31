import { expect, look, say, test } from "./film";
import { Code } from "./machine";
import { type Line, Mind } from "./mind";
import { member } from "./person";
import { Agent, asSam, inPerson, open, signIn } from "./product";

// What people find at first, with everything that waits for a click still waiting.
test.use({ full: false });

const GOAL = "Someone who returns one of three things gets the money for that one.";
const PLAN = [
  { create: { name: "work", title: "Work out what one thing of an order cost", criteria: ["Nobody gets back more than they paid"] } },
  { create: { title: "Say it on the receipt", blocked_by: ["$work"] } },
];
// The one that the agent does not finish.
const LEFT = "Thank them for the answer";
const use = (operation: string, input: object): [string, object] => ["use", { operation, input }];
const finish = (summary: string): Line => ({ uses: [["finish", { outcome: "done", summary }]] });

test("someone says a goal, an agent proposes the tickets, and another does them", { tag: "@film" }, async ({ page, request, browser }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Giveback", handle: "giveback", visibility: "organization" });
  const code = await Code.create(boss, "returns-desk", { "refund.sh": "echo all of it\n" });
  code.push("one-thing", { "refund.sh": "echo one of them\n" }, "Give back the price of one thing");
  const said = (messages: { content: string }[]) => JSON.stringify(messages);
  // What each agent says: by what it was told, and how often it has answered.
  const given: string[] = [];
  const mind = new Mind((turn, messages) => {
    const told = said(messages);
    const proposal = /proposal:([a-z0-9]+)/.exec(told)?.[1];
    if (told.includes("Break a goal into tickets")) return ([{ uses: [use("proposals.get", { proposal })] }, { uses: [use("proposals.write", { proposal, changes: PLAN, remarks: "Whole orders are left out. That works already." })] }, finish("Two tickets. The second waits for the first.")] as Line[])[Math.min(turn, 2)] as Line;
    const ticket = /ticket:([a-z0-9]+) was assigned to you/.exec(told)?.[1] ?? "";
    if (!given.includes(ticket)) given.push(ticket);
    const lines: Line[] = [
      { uses: [use("tickets.context", { ticket })] },
      { uses: [use("tickets.claim", { ticket })] },
      ...(given[0] === ticket
        ? ([
            {
              uses: [
                ["ask", { question: "Three things for the price of two: what does one of them cost?", options: [{ label: "A third of what was paid", consequence: "Nobody ever gets back more than they paid." }, { label: "Its price on the shelf", consequence: "Someone can get back more than they paid." }], recommended: 0, hours: 24, on_silence: "stop" }],
              ],
            },
            { uses: [use("pulls.create", { repo: code.id, branch: "one-thing", title: "Give back the price of one thing", description: "A third of what was paid, as you decided.", unsure: {}, closes: [ticket] })] },
          ] as Line[])
        : told.includes(LEFT)
          ? []
          : [{ uses: [use("tickets.finish", { ticket, epoch: 1 })] }]),
    ];
    if (told.includes(LEFT) && turn >= lines.length) return { uses: [["finish", { outcome: "partly", summary: "The words are there, the letter is not.", not_done: ["Send it"] }]] };
    return lines[turn] ?? finish("It is ready to be looked at.");
  }, 100);
  let provider: { id: string } | undefined;
  try {
    provider = await boss.use("providers_connect", { kind: "compatible", name: "Models for giving back", address: await mind.start(), models: [{ name: "giveback-large", context: 100_000, output: 4000, costs: { input: 3, output: 15 } }] });
    const agent = async (name: string, about: string, tools: string) => boss.use("agents_save", { text: `name = "${name}"\nabout = "${about}"\nmodel = "giveback-large"\ninstructions = "Keep it small."\ntools = [${tools}]\nmay = { write = ["team:giveback", "repo:${code.id}"] }\nlimits = { dollars = 1 }` });
    const finder = await agent("Pathfinder", "Breaks goals into tickets", '"proposals.*", "tickets.get"');
    const mender = await agent("Mender", "Does what a ticket asks for", '"tickets.*", "pulls.*"');

    await signIn(page);
    const sams = await page.context().cookies();
    // Other scripts leave Sam more than Now lists. Gwen has nothing else to do.
    const gwen = await member(browser, "Gwen Ives");
    for (const place of ["team:giveback", `repo:${code.id}`]) await boss.use("access_give", { place, to: { member: gwen.id }, level: "manage" });
    for (const { agent } of [finder, mender]) await asSam(request, "access_set_sponsor", { agent: agent.id, sponsor: { member: gwen.id } });
    await page.context().addCookies(gwen.cookies);
    await open(page, "plans");
    await say(page, "Gwen wants something, and writes it down as a goal. The tickets are for the agents to find.");
    await page.getByRole("button", { name: "New project" }).click();
    const form = page.getByRole("dialog");
    await form.getByLabel("Name").fill("Give back a part of an order");
    await form.getByRole("textbox", { name: /^Goal/ }).fill(GOAL);
    await expect(form.getByLabel("Target date")).toBeHidden();
    // The only team there is is chosen already.
    if (!(await form.getByRole("button", { name: "Remove Giveback" }).isVisible())) {
      await form.getByRole("combobox", { name: "Teams" }).fill("Giveback");
      await page.getByRole("option", { name: "Giveback" }).click();
    }
    await look(page);
    await form.getByRole("button", { name: "Create project" }).click();

    // A goal without tickets says what comes next, and nothing about how it stands.
    await expect(page.getByRole("heading", { name: "Give back a part of an order" })).toBeVisible();
    await expect(page.getByRole("heading", { name: "Where it stands" })).toHaveCount(0);
    const goal = page.url();
    await page.getByRole("button", { name: "Have an agent propose tickets" }).click();
    await expect(form.getByLabel("What should be true when it is all done")).toHaveValue(GOAL);
    await expect(form.getByLabel("Who should propose").locator("option:checked")).toHaveText("Pathfinder");
    await say(page, "The goal is filled in already, and so is the agent that can do this.");
    await page.screenshot({ path: "../evidence-out/given-ask.png" });
    await form.getByRole("button", { name: "Ask for a proposal" }).click();

    await expect(page.getByRole("heading", { name: "Say it on the receipt" })).toBeVisible({ timeout: 30_000 });
    await say(page, "It proposes two tickets. The second waits for the first. Nothing exists yet.");
    await page.screenshot({ path: "../evidence-out/given-proposal.png" });
    await page.getByRole("button", { name: "Create and give to" }).click();
    await page.getByRole("menuitem", { name: /Mender/ }).click();
    await expect(page).toHaveURL(goal);
    await expect(page.getByRole("heading", { name: "Open tickets" })).toBeVisible();
    await say(page, "One click creates them and gives them to an agent. It starts on the first by itself.");

    await open(page, "home");
    const question = page.getByRole("link", { name: /Three things for the price of two/ }).first();
    await expect(question).toBeVisible({ timeout: 30_000 });
    await question.click();
    await say(page, "It asks before it guesses. The question comes to Gwen.");
    await page.screenshot({ path: "../evidence-out/given-question.png" });
    await page.getByRole("radio", { name: /A third of what was paid/ }).check();
    await page.getByRole("button", { name: /^Answer/ }).click();

    const change = page.getByRole("link", { name: /Give back the price of one thing/ }).first();
    await expect(change).toBeVisible({ timeout: 30_000 });
    await say(page, "It went on with the answer. Now its change is here, and all it needs is Gwen.");
    await change.click();
    const { items } = await boss.use("tickets_list", { team: "giveback" });
    const second = items.find((x: { title: string }) => x.title === "Say it on the receipt").id;
    await open(page, `tickets/t/${second}`);
    await expect(page.getByText("was given this and begins once nothing holds it up.")).toBeVisible();
    await page.screenshot({ path: "../evidence-out/given-waits.png" });
    await say(page, "The second ticket is given as well, and says what it waits for.");

    await open(page, "home");
    await change.click();
    await page.getByRole("link", { name: "Review", exact: true }).click();
    await expect(page.getByRole("heading", { name: "Give back the price of one thing" })).toBeVisible();
    await page.screenshot({ path: "../evidence-out/given-change.png" });
    await page.getByRole("button", { name: "Merge", exact: true }).first().click();
    const sure = page.getByRole("alertdialog").getByRole("button", { name: "Merge", exact: true });
    await sure.click();
    await expect(page.getByText("Merged").first()).toBeVisible();
    await page.screenshot({ path: "../evidence-out/given-merged.png" });
    await open(page, `tickets/t/${second}`);
    await expect(page.getByText("Done", { exact: true }).first()).toBeVisible({ timeout: 30_000 });
    await page.screenshot({ path: "../evidence-out/given-second.png" });
    await say(page, "Merging finished the first ticket, so the agent did the second. Nobody had to tell it.");
    await page.goto(goal);
    await expect(page.getByRole("heading", { name: "Is the goal reached?" })).toBeVisible();
    await expect(page.getByRole("listitem").filter({ hasText: "Without the evidence it needs" })).toBeVisible();
    await page.screenshot({ path: "../evidence-out/given-goal.png" });
    await say(page, "Both tickets are done. Whether the goal is reached is for Gwen to say, and one of them lacks its evidence.");

    // A single ticket is given with one click, and says why if the agent cannot begin.
    const third = (await boss.use("tickets_create", { team: "giveback", title: LEFT })).id;
    await open(page, `tickets/t/${third}`);
    const give = page.getByRole("button", { name: "Give to Mender" });
    await expect(give).toBeVisible();
    await page.screenshot({ path: "../evidence-out/given-one.png" });
    await give.click();
    await expect(page.getByText("The agent stopped before this was finished")).toBeVisible({ timeout: 30_000 });
    await page.screenshot({ path: "../evidence-out/given-stopped.png" });
    await say(page, "This time the agent stopped halfway. It lets go of the ticket and says so.");
    await open(page, "home");
    await page.getByRole("link", { name: LEFT }).first().click();
    await expect(page.getByText("Mender stopped before this was finished.")).toBeVisible();
    await expect(page.getByRole("button", { name: "Give it again" })).toBeVisible();
    await page.screenshot({ path: "../evidence-out/given-stopped-now.png" });
    await say(page, "It is on Now as well. One click gives it again.");
    const fourth = (await boss.use("tickets_create", { team: "giveback", title: "Thank them again" })).id;
    await boss.use("agents_pause", { agent: mender.agent.id, why: "To look at what it does" });
    await boss.use("tickets_give", { ticket: fourth, agent: mender.agent.id });
    await open(page, `tickets/t/${fourth}`);
    await expect(page.getByText("The agent could not start")).toBeVisible({ timeout: 30_000 });
    await page.screenshot({ path: "../evidence-out/given-not.png" });
    await page.context().addCookies(sams);
    await inPerson(page, "agents_resume", { agent: mender.agent.id });
    await page.getByRole("button", { name: "Try again" }).click();
    await expect(page.getByText("Done", { exact: true }).first()).toBeVisible({ timeout: 30_000 });
  } finally {
    if (provider) await boss.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});
