import { expect, look, say, test } from "../film";
import { member } from "../person";
import { Agent, open } from "../product";
import { Cast, eventually, onScreen, use } from "./workshop";

const WISH = "When a customer's question becomes a ticket in our team, have Helper look whether we answered it before, and tell the channel help-desk what to say.";

test("J5: someone builds a workflow without reading documentation", { tag: "@film" }, async ({ page, request, browser }) => {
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
    await open(page, "agents");
    await say(page, "Nora leads the help desk. She never built a workflow, and she has not read how. She only knows what she wants.");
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
    await expect(drawing.getByRole("button", { name: /^Starts with/ })).toContainText("A ticket was created");
    await expect(page.getByText("No mistakes")).toBeVisible();
    await say(page, "One sentence, and here is a first version, as a drawing. It says what starts it, and what happens then.");
    await look(page);

    await drawing.getByRole("button", { name: "Add a step after Look for an earlier answer" }).click();
    await say(page, "She wants to have a look before others read it. So she adds a question in between.");
    await page.getByRole("menuitem", { name: /^Question/ }).click();
    const details = page.getByRole("complementary", { name: "Details" });
    await details.getByLabel("Name", { exact: true }).fill("Ask Nora");
    await details.getByLabel("Question", { exact: true }).fill("Is this right? ");
    await details.getByText("Values you can use").click();
    await say(page, "What the agent finds goes into the question. The values that she can use are listed, so nothing has to be known by heart.");
    await details.getByRole("button", { name: "steps.look.output.summary" }).click();
    await expect(details.getByLabel("Question", { exact: true })).toHaveValue("Is this right? {{ steps.look.output.summary }}");
    await expect(page.getByText("No mistakes")).toBeVisible();
    await expect(drawing.getByRole("button", { name: /^Tell the help desk/ })).toContainText("Comes after ask");
    await say(page, "The last step waits for the answer now. The drawing shows that by itself.");
    await page.getByRole("button", { name: "Save workflow" }).click();
    await expect(page.getByRole("button", { name: "Turn on" })).toBeVisible();

    await say(page, "It is saved, and does nothing yet. First she wants to see what it would do.");
    await page.getByRole("link", { name: "Test this" }).click();
    await expect(page.getByRole("list", { name: "Past events" }).getByText("How hot should the water be")).toBeVisible();
    await expect(page.getByRole("radio").first()).toBeChecked();
    await say(page, "It can be tested with something that really happened: this question came in before she began.");
    await page.getByRole("button", { name: "Test workflow" }).click();
    await expect(page.getByText("This was a test. Nothing outside of it changed.")).toBeVisible();
    const steps = page.getByRole("region", { name: "Steps" }).or(page.locator(".workflows-steps").first()).first();
    await expect(steps.getByText("Helper", { exact: true })).toBeVisible();
    await expect(steps.getByRole("link", { name: "help-desk" })).toBeVisible();
    await expect(page.getByText(/It costs \$1\.00 at most/)).toBeVisible();
    await say(page, "Each step says what it would do, and what it would cost: one dollar at most.");
    await look(page);
    await page.getByRole("link", { name: "Test again" }).click();
    await say(page, "To see the rest too, she writes down what Helper might find.");
    await page.getByLabel("Look for an earlier answer").selectOption({ label: "Uses a result that I write" });
    await page.getByLabel("What it reports at the end").fill("80 degrees, for two minutes.");
    await page.getByRole("button", { name: "Test workflow" }).click();
    await expect(page.getByText("Is this right? 80 degrees, for two minutes.").first()).toBeVisible();
    await look(page);
    expect(await posted()).toBe(before);
    await say(page, "This is the question that she would get. Nobody was asked, and nothing was posted.");

    await page.getByRole("link", { name: "Answer what we answered before" }).first().click();
    await page.getByRole("button", { name: "Turn on" }).click();
    const turning = page.getByRole("dialog");
    await expect(turning).toContainText("Change things in help-desk");
    await say(page, "It is what she wanted, so she turns it on. Plumbline says once more what it will be able to do.");
    await turning.getByRole("button", { name: "Turn on" }).click();
    await expect(turning).toHaveCount(0);

    await asker.use("tickets_create", { team: "help", title: "Is boiling water too hot for green tea?" });
    await say(page, "The next customer asks. This time it is not a test.");
    const run = async () => (await boss.use("runs_list", { limit: 20 })).items.find((r: { workflow: string; trial?: object; event?: object }) => page.url().includes(r.workflow) && !r.trial);
    await eventually(async () => (await run())?.state, 60).toBe("waiting");
    await open(page, `workflows/run/${(await run()).id}`);
    await expect(page.getByText(FOUND).first()).toBeVisible();
    await say(page, "Helper found an answer, and now it is up to Nora.");
    await page.getByRole("button", { name: "Yes", exact: true }).first().click();
    await eventually(posted, 30).toBe(before + 1);
    await open(page, `chat/c/${channel}`);
    await expect(page.getByText(FOUND).first()).toBeVisible();
    await say(page, "She said yes, so the help desk can read it. Nora built this herself, in a few minutes.");
    await say(page, "In this film a script stood in for the model that wrote the draft and for Helper. All the rest is the product.");
  } finally {
    await says.stop();
  }
});
