import { begin, expect, look, say, test } from "../film";
import { member } from "../person";
import { Agent, backTo, open } from "../product";
import { Cast, eventually, onScreen, use } from "../journeys/workshop";

const WISH = "When a customer's question becomes a ticket in our team, have Helper look whether we answered it before, and tell the channel help-desk what to say.";

test.use({ full: false });
test("someone builds a workflow from one sentence", { tag: "@film" }, async ({ page, request, browser }) => {
  const nora = await member(browser, "Nora Vidal");
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Help desk", handle: "help" });
  await boss.use("access_give", { place: "team:help", to: { member: nora.id }, level: "manage" });
  const channel = (await boss.use("chat_create_channel", { name: "help-desk", purpose: "What customers ask", teams: ["help"] })).id as string;
  await boss.use("chat_add_members", { channel, members: [nora.id] });

  const FOUND = "Yes, in March. Green tea is best at 80 degrees, for two minutes.";
  const draft = (helper: string) => `name = "Answer what we answered before"
about = "Looks for an earlier answer to each new question, and tells the help desk"
on = [{ event = "ticket.created", place = "team:help" }]

[may]
read = ["team:help"]
write = ["channel:${channel}"]

[limits]
dollars = 1

[[steps]]
id = "look"
name = "Look for an earlier answer"
agent = { agent = "${helper}", task = "Did we answer {{ event.subject }} before? Say what we said." }

[[steps]]
id = "tell"
name = "Tell the help desk"
act = { op = "chat.post", input = { conversation = "channel:${channel}", text = "{{ event.subject }}: {{ steps.look.output.summary }}" } }
`;
  let helper = "";
  const says = new Cast(boss, "help-large", [
    { when: WISH, says: [() => ({ uses: [["propose", { text: draft(helper), about: "Helper looks for an earlier answer to each new ticket of Help desk, and what it finds is posted in help-desk. It can write nowhere else." }]] })] },
    {
      when: "You know what the help desk said before.",
      says: [
        { thought: "I look for tickets about the same thing.", uses: [use("tickets.list", { team: "help" })] },
        { uses: [["finish", { outcome: "done", summary: FOUND }]] },
      ],
    },
  ]);
  await says.start();
  try {
    const agent = await boss.use("agents_save", {
      text: `name = "Helper"\nabout = "Finds what the help desk said before"\nmodel = "help-large"\ntools = ["tickets.list", "tickets.get", "search.find"]\nmay = { read = ["team:help"] }\nlimits = { dollars = 0.5 }\ninstructions = "You know what the help desk said before. Look for the same question, and say what the answer was."`,
    });
    helper = agent.agent.id;
    // What happened before anybody thought of a workflow.
    const asker = onScreen(request, nora);
    await asker.use("tickets_create", { team: "help", title: "How hot should the water be for green tea?" });
    const posted = async () => (await boss.use("chat_read", { conversation: `channel:${channel}` })).messages.length;
    const before = await posted();

    await page.context().addCookies(nora.cookies);
    await open(page, "workflows");
    begin(page);
    await say(page, "Nora wants help with questions that customers ask again and again. She has never built a workflow.");
    await page.getByRole("link", { name: "New workflow" }).first().click();
    const describe = page.getByRole("region", { name: "Describe it" });
    await page.getByRole("button", { name: /^Belongs to/ }).click();
    await page.getByRole("menuitem", { name: "Help desk" }).click();
    await expect(page.getByText("Belongs to Help desk")).toBeVisible();
    await describe.getByLabel("Say what it should do").fill(WISH);
    const model = page.getByLabel("Model that writes it");
    if (await model.count()) await model.selectOption("help-large");
    await describe.getByRole("button", { name: "Write it" }).click();
    const drawing = page.getByRole("group", { name: /^Steps of/ });
    await expect(drawing.getByRole("button", { name: /^Look for an earlier answer/ })).toBeVisible({ timeout: 60_000 });
    await expect(drawing.getByRole("button", { name: /^Starts with/ })).toContainText("A ticket is made");
    await expect(page.getByText("No mistakes")).toBeVisible();
    await say(page, "She writes one sentence and gets a drawing: what starts it, which agent works, and what happens then.");
    await look(page);

    await drawing.getByRole("button", { name: "Add a step after Look for an earlier answer" }).click();
    await say(page, "She wants to read each answer before others do, so she adds a question in between.");
    await page.getByRole("menuitem", { name: /^Question/ }).click();
    const details = page.getByRole("complementary", { name: "Details" });
    await details.getByLabel("Name", { exact: true }).fill("Ask Nora");
    await details.getByLabel("Question", { exact: true }).fill("Is this right? ");
    await details.getByRole("group", { name: "Put in" }).getByRole("button", { name: "What Look for an earlier answer reported" }).click();
    await expect(details.getByLabel("Question", { exact: true })).toHaveValue("Is this right? {{ steps.look.output.summary }}");
    await expect(page.getByText("No mistakes")).toBeVisible();
    await expect(drawing.getByRole("button", { name: /^Tell the help desk/ })).toContainText("Comes after Ask Nora.");
    await page.getByRole("button", { name: "Save workflow" }).click();
    await expect(page.getByRole("button", { name: "Turn on" })).toBeVisible();

    await say(page, "Before turning it on, she tests it with a question that really came in.");
    await page.getByRole("link", { name: "Test this" }).click();
    await expect(page.getByRole("list", { name: "Past events" }).getByText("How hot should the water be")).toBeVisible();
    await expect(page.getByRole("radio").first()).toBeChecked();
    await page.getByRole("button", { name: "Test workflow" }).click();
    await expect(page.getByText("This was a test. Nothing outside of it changed.")).toBeVisible();
    const steps = page.getByRole("region", { name: "Steps" }).or(page.locator(".workflows-steps").first()).first();
    await expect(steps.getByText("Helper", { exact: true })).toBeVisible();
    await expect(steps.getByRole("link", { name: "help-desk" })).toBeVisible();
    await expect(page.getByText(/It costs \$1\.00 at most/)).toBeVisible();
    await say(page, "It shows what each step would do and what it can cost: one dollar at most. Nothing was really sent.");
    await backTo(page, "Answer what we answered before");
    await page.getByRole("button", { name: "Turn on" }).click();
    const turning = page.getByRole("dialog");
    await expect(turning).toContainText("Change things in help-desk");
    await say(page, "She turns it on. Plumbline says once more what it will be allowed to do.");
    await turning.getByRole("button", { name: "Turn on" }).click();
    await expect(turning).toHaveCount(0);

    await asker.use("tickets_create", { team: "help", title: "Is boiling water too hot for green tea?" });
    await say(page, "The next customer asks, and this time it is real.");
    const run = async () => (await boss.use("runs_list", {})).items.find((r: { workflow: string; trial?: object; event?: object }) => page.url().includes(r.workflow) && !r.trial);
    await eventually(async () => (await run())?.state, 60).toBe("waiting");
    await open(page, `workflows/run/${(await run()).id}`);
    await expect(page.getByText(FOUND).first()).toBeVisible();
    await say(page, "The agent found the earlier answer, and waits for Nora.");
    await page.getByRole("button", { name: "Yes", exact: true }).first().click();
    await eventually(posted, 30).toBe(before + 1);
    await open(page, `chat/c/${channel}`);
    await expect(page.getByText(FOUND).first()).toBeVisible();
    await say(page, "She says yes, and the whole help desk can read it.");
  } finally {
    await says.stop();
  }
});
