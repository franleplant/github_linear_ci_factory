import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { Agent, open, org, signIn } from "./product";
import { fits } from "./views";

const filming = process.env.RECORD === "1";
/** What the stand-in model says, one answer after another. */
const script: Line[] = [
  {
    thought: "I read the report first.",
    uses: [["plan", { milestones: [{ text: "Read the report", done: false }, { text: "Open what has to be done first", done: false }, { text: "Say what I found", done: false }] }]],
  },
  { uses: [["use", { operation: "tickets.list", input: { team: "support" } }]] },
  {
    thought: "The report does not say which browser it was. Someone has to ask before anybody can fix it.",
    uses: [
      ["plan", { milestones: [{ text: "Read the report", done: true }, { text: "Open what has to be done first", done: false }, { text: "Say what I found", done: false }] }],
      ["use", { operation: "tickets.create", input: { team: "support", title: "Ask which browser the export fails in" } }],
    ],
  },
  { uses: [["plan", { milestones: [{ text: "Read the report", done: true }, { text: "Open what has to be done first", done: true }, { text: "Say what I found", done: false }] }]] },
  {
    uses: [
      ["finish", { outcome: "partly", summary: "The report does not say which browser the export fails in, so I opened a ticket to ask.", not_done: ["Finding the cause, which needs the browser"], attention: ["Reports have no field for the browser. Adding one would save this question."] }],
    ],
  },
];

test("a person connects a model, describes an agent, and watches it work on a new ticket", { tag: "@film" }, async ({ page, request }) => {
  const mind = new Mind((turn) => script[Math.min(turn, script.length - 1)] as Line, filming ? 6000 : 200);
  const address = await mind.start();
  try {
    const owner = Agent.owner(request);
    await owner.use("access_create_team", { handle: "support", name: "Support" });

    await signIn(page);
    await open(page, "agents/models");
    await say(page, "Agents think with a model. Sam connects one here, with the organization's own account.");
    await page.getByRole("button", { name: "Connect another model" }).click();
    await page.getByLabel("What to call it").fill("Our own models");
    await page.getByLabel("Address").fill(address);
    await page.getByLabel("API key").fill("a-key-that-is-sealed");
    await page.getByLabel("Model, as the service calls it").fill("sorter-large");
    await page.getByRole("button", { name: "Connect", exact: true }).click();
    await expect(page.getByRole("region", { name: "Our own models" })).toContainText("Works");
    await say(page, "The key is sealed. Nobody can read it back, not even Sam.");

    await page.getByRole("link", { name: "Agents", exact: true }).last().click();
    await page.getByRole("link", { name: "New agent" }).click();
    await say(page, "An agent is instructions, a model, and only the access it needs.");
    await page.getByLabel("Name", { exact: true }).fill("Sorter");
    await page.getByLabel("What it is for").fill("Sorts new reports");
    await page.getByLabel("Instructions").fill("Read each report carefully. Never guess what is missing. Ask for it.");
    await page.locator("summary", { hasText: /^Tickets$/ }).first().click();
    await page.getByRole("checkbox", { name: "Everything here, also what is added later" }).filter({ visible: true }).check();
    await page.getByRole("combobox", { name: "Access to Support" }).selectOption("can change");
    await say(page, "The same agent can be read and changed as text.");
    await page.getByRole("button", { name: "Text", exact: true }).click();
    await expect(page.getByLabel("The agent as text")).toHaveValue(/write = \["team:support"\]/);
    await page.getByRole("button", { name: "Form", exact: true }).click();
    await expect(page.getByLabel("Name", { exact: true })).toHaveValue("Sorter");
    await page.getByRole("button", { name: "Create agent" }).click();
    await expect(page.getByRole("heading", { name: "Sorter" })).toBeVisible();
    await page.screenshot({ path: "../evidence-out/agent.png", fullPage: true });

    await page.getByRole("navigation", { name: "Main screens" }).getByRole("link", { name: "Agents" }).click();
    await say(page, "Now the workflow that gives Sorter its work. Sam draws it.");
    await page.getByRole("link", { name: "New workflow" }).click();
    await page.getByRole("button", { name: /^Belongs to/ }).click();
    await page.getByRole("menuitem", { name: "Support" }).click();
    await expect(page.getByText("Belongs to Support")).toBeVisible();
    const panel = page.getByRole("complementary", { name: "Details" });
    await panel.getByLabel("Name").fill("Sort new reports");
    await panel.getByText("What it may do").click();
    await panel.getByLabel("Places it can change").fill("team:support");
    await say(page, "It starts when something happens. Any event in Plumbline can do that.");
    await page.getByRole("button", { name: /^Starts with/ }).click();
    await panel.getByRole("button", { name: "Add a start" }).click();
    await panel.getByRole("combobox", { name: "Which event" }).fill("ticket.created");
    await page.getByRole("option", { name: /ticket\.created/ }).click();
    // Nobody types the next thing before the first one shows, but a script on a busy machine does.
    await expect(panel.getByRole("combobox", { name: "Choose another event" })).toBeVisible();
    await panel.getByLabel("Only if").fill("event.by == 'person'");
    await say(page, "Then steps hang below it: agents, commands, questions, actions.");
    await page.getByRole("button", { name: "Add a step at the start" }).click();
    await page.getByRole("menuitem", { name: /^Agent/ }).click();
    await panel.getByLabel("Name", { exact: true }).fill("Sort the report");
    await panel.getByRole("combobox", { name: "Agent" }).selectOption({ label: "Sorter: Sorts new reports" });
    await panel.getByLabel("Task").fill("Say what is missing, and open what has to be done first. The report is ");
    await panel.getByText("Values you can use").click();
    await panel.getByRole("button", { name: "event.subject" }).click();
    await expect(panel.getByLabel("Task")).toHaveValue(/The report is \{\{ event\.subject \}\}$/);
    await expect(page.getByText("No mistakes")).toBeVisible();
    await expect(page.getByRole("button", { name: "Undo" })).toBeEnabled();
    await page.screenshot({ path: "../evidence-out/builder.png" });
    await say(page, "Plumbline checks it all the time, and says what it could do.");
    await panel.getByRole("button", { name: "The whole workflow" }).click();
    await expect(panel.getByRole("heading", { name: "Once it is on, it can" })).toBeVisible();
    await page.getByRole("button", { name: "Save workflow" }).click();
    await say(page, "It does nothing until it is turned on.");
    await page.getByRole("button", { name: "Turn on" }).click();
    await page.getByRole("dialog").getByRole("button", { name: "Turn on" }).click();
    await expect(page.getByRole("button", { name: "Pause workflow" })).toBeVisible();
    await page.getByRole("navigation", { name: "Main screens" }).getByRole("link", { name: "Agents" }).click();
    await say(page, "Now every new Support ticket goes to Sorter. Someone reports a problem.");
    await owner.use("tickets_create", { team: "support", title: "Export does nothing" });

    const lane = page.locator(".lane").filter({ hasText: "Sort new reports" });
    await expect(lane.getByText("Running").last()).toBeVisible();
    await look(page);
    await say(page, "The ticket started a run. Sam opens it to watch.");
    await lane.locator(".work-open").first().click();
    const run = page.getByRole("dialog");
    await expect(run.getByRole("list", { name: "Its plan" })).toContainText("Open what has to be done first");
    await say(page, "This is live: its plan, what it is doing now, and what it has cost.");
    await expect(run.locator(".outcome").getByText("Partly done")).toBeVisible({ timeout: filming ? 60_000 : 15_000 });
    await expect(run).toContainText("which browser the export fails in");
    await look(page);
    await say(page, "It says plainly what it did, what it did not do, and what a person should look at.");
    await run.getByRole("button", { name: "Show its record" }).click();
    await expect(run.getByText("It was given this task")).toBeVisible();
    await run.getByText("New ticket", { exact: true }).scrollIntoViewIfNeeded();
    await page.screenshot({ path: "../evidence-out/agent-run.png" });
    await say(page, "Its record keeps everything it was told, said, did and got back.");
    await page.keyboard.press("Escape");

    // Opened by the agent, under its own name.
    await open(page, "tickets/support/open");
    await expect(page.getByText("Ask which browser the export fails in")).toBeVisible();
    await say(page, "And here is the ticket that Sorter opened, with its own access and under its own name.");
    // Before that, it was only tried whether the model works.
    const told = mind.heard.find((h) => JSON.stringify(h.messages).includes("Never guess what is missing"));
    expect(told?.model).toBe("sorter-large");
  } finally {
    // Nothing may start work with a model that is gone.
    const all = await Agent.owner(request).use("workflows_list", { place: "team:support" });
    for (const w of all.items) await Agent.owner(request).use("workflows_pause", { workflow: w.id });
    // Nor may other scripts be offered it.
    const models = await Agent.owner(request).use("providers_list", {});
    for (const x of models.items.filter((x: { name: string }) => x.name === "Our own models")) await Agent.owner(request).use("providers_disconnect", { provider: x.id });
    mind.stop();
  }
});

test("work on every line reads well in the dark and on a phone", async ({ page }) => {
  await signIn(page);
  await open(page, "agents");
  await expect(page.locator(".lane").first()).toBeVisible();
  await fits(page, "the agents");
  await page.screenshot({ path: "../evidence-out/flow.png", fullPage: true });
  await page.emulateMedia({ colorScheme: "dark" });
  await page.screenshot({ path: "../evidence-out/flow-dark.png", fullPage: true });
  await page.setViewportSize({ width: 390, height: 800 });
  await fits(page, "the agents on a phone");
  await page.screenshot({ path: "../evidence-out/flow-phone.png", fullPage: true });
  await page.goto(`/${org}/agents/new`);
  await expect(page.getByLabel("Name", { exact: true })).toBeVisible();
  await page.screenshot({ path: "../evidence-out/agent-form-phone.png", fullPage: true });
});

test("a manager lets one workflow publish from a private team, takes it back, and stops agents in that team alone", async ({ page, request }) => {
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { handle: "payroll", name: "Payroll", visibility: "private" });
  await owner.use("access_create_team", { handle: "news", name: "News" });
  await owner.use("workflows_save", { place: "team:payroll", text: 'name = "Tell everyone"\non = [{ by_hand = true }]\n[[steps]]\nid = "a"\nrun = "true"\n' });
  await signIn(page);
  await open(page, "members/t/payroll");
  await page.getByRole("button", { name: "Allow publishing" }).click();
  const form = page.getByRole("dialog");
  await form.getByLabel("Where the workflow belongs").selectOption("Payroll");
  await form.getByRole("combobox", { name: "Workflow", exact: true }).fill("Tell");
  await page.getByRole("option", { name: "Tell everyone" }).click();
  await form.getByLabel("Where it may publish").selectOption("News");
  await form.getByRole("button", { name: "Allow", exact: true }).click();
  const allowed = page.getByRole("list", { name: "Allowed to publish" });
  await expect(allowed).toContainText("may publish to News");
  await page.screenshot({ path: "../evidence-out/publishing.png" });
  await allowed.getByRole("button", { name: "Stop allowing it" }).click();
  await page.getByRole("alertdialog").getByRole("button", { name: "Stop allowing it" }).click();
  await expect(allowed).toBeHidden();

  await open(page, "agents");
  await page.getByRole("button", { name: "Stop all agents" }).click();
  await page.getByRole("dialog").getByLabel("Where", { exact: true }).selectOption("Payroll");
  await page.getByRole("button", { name: "Stop them now" }).click();
  await expect(page.locator("#main")).toContainText("Agents in Payroll are stopped");
  await page.screenshot({ path: "../evidence-out/stopped.png" });
  await page.getByRole("button", { name: "Lift, and keep runs paused" }).click();
  await expect(page.locator("#main")).not.toContainText("are stopped");
});
