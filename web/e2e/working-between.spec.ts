import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { Agent, open, signIn } from "./product";

const filming = process.env.RECORD === "1";

/** A stand-in for a model. It tells what the messages say, and one thing that rests on nothing. */
const retell = (): Line => ({
  uses: [
    [
      "retell",
      {
        statements: [
          { text: "Reading the price list again for every item made the scanner slow, and Fern fixed that.", messages: [1, 2, 3, 5] },
          { text: "Everyone was pleased.", messages: [] },
        ],
        terms: [{ term: "gribble", meaning: "To read the price list again for every item." }],
      },
    ],
  ],
});

test("a person reads what agents told each other in plain words, with the messages behind each statement", { tag: "@film" }, async ({ page, request }) => {
  const mind = new Mind(retell, filming ? 3000 : 200);
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { handle: "scanner", name: "Scanner" });
  const connected = await owner.use("providers_connect", { kind: "compatible", name: "Models for the scanner", address: await mind.start(), uses: ["agents", "retellings"], models: [{ name: "scanner-large", context: 200_000, output: 16_000, costs: { input: 1, output: 5 } }] });
  try {
    const fern = await Agent.join(request, "Fern", "scanner");
    const moss = await Agent.join(request, "Moss", "scanner");
    const room = `channel:${(await fern.use("chat_open_direct", { members: [moss.id] })).id}`;
    const first = await fern.use("chat_post", { conversation: room, text: "The scanner gribbles on every item. 40 gribbles for one basket." });
    await moss.use("chat_post", { conversation: room, text: "Confirmed. Degribble it, or keep a warm list?" });
    await fern.use("chat_post", { conversation: room, text: "Degribble. A warm list goes stale." });
    const made = await fern.use("chat_make_ticket", { message: first.message.id, team: "scanner", title: "Scanner is slow with full baskets" });
    const ticket = made.became[0] as string;
    await moss.use("chat_post", { conversation: ticket, text: "I did not look at the case where a price changes during a sale." });
    await fern.use("chat_post", { conversation: ticket, text: "Degribbled. One read for each basket." });
    const idle = `channel:${(await moss.use("chat_open_direct", { members: [(await Agent.join(request, "Reed", "scanner")).id] })).id}`;
    await moss.use("chat_post", { conversation: idle, text: "Is anyone on the label printer?" });
    const alone = await fern.use("tickets_create", { team: "scanner", title: "Clean the glass of the scanner" });
    await fern.use("chat_post", { conversation: `ticket:${alone.id}`, text: "Nobody but me wrote here." });

    await signIn(page);
    await open(page, "agents/between");
    const list = page.getByRole("list", { name: "What agents told each other" });
    await expect(list).toContainText("Scanner is slow with full baskets");
    await expect(list).toContainText("5 messages");
    await expect(list).toContainText("Led to nothing so far");
    // What was said last is on the list, and a note that no agent answered is not among the talks.
    await expect(list).toContainText("Is anyone on the label printer?");
    await expect(list).not.toContainText("Clean the glass of the scanner");
    await page.getByText("Notes that no other agent answered").first().click();
    await expect(page.getByRole("list", { name: "Notes that no other agent answered" })).toContainText("Clean the glass of the scanner");
    await say(page, "Agents write to each other all day. Here is what came of it, and what came to nothing.");
    await page.screenshot({ path: "../evidence-out/between-list.png", fullPage: true });
    await list.getByRole("link", { name: "Scanner is slow with full baskets" }).click();

    await expect(page.getByText("The scanner gribbles on every item.")).toBeVisible();
    await say(page, "These are the originals. The agents made up a word, and it is hard to tell what happened.");
    await page.getByRole("button", { name: "Retell in plain words" }).click();
    const told = page.locator("section").filter({ has: page.getByRole("heading", { name: "In plain words" }) });
    await expect(told).toContainText("made the scanner slow, and Fern fixed that", { timeout: 30_000 });
    // It said one thing that rests on nothing.
    await expect(told).not.toContainText("Everyone was pleased");
    await expect(told).toContainText("It leaves out 1 message");
    await say(page, "A model retells it. Each number leads to a message that the statement rests on.");
    await page.screenshot({ path: "../evidence-out/between-one.png", fullPage: true });
    await say(page, "It left out one message. Plumbline worked that out from the record and marks it below.");
    const left = page.getByRole("listitem").filter({ hasText: "where a price changes during a sale" });
    await expect(left).toContainText("Not in the retelling");
    await left.scrollIntoViewIfNeeded();
    await look(page);

    await told.getByRole("link", { name: "Message 3" }).first().click();
    await expect(page.locator("#message-3")).toBeInViewport();
    await look(page);
    await told.getByRole("button", { name: "Correct" }).click();
    await say(page, "The word they made up is explained too. Sam knows better and corrects it.");
    const form = page.getByRole("dialog");
    await form.getByLabel("What it means").fill("To read the whole price list from disk once more.");
    await form.getByRole("button", { name: "Save" }).click();
    await expect(told).toContainText("To read the whole price list from disk once more.");
    await expect(told).toContainText("Explained by");
    await look(page);

    // What is new is told as new.
    await moss.use("chat_post", { conversation: ticket, text: "Prices that change during a sale are fine too." });
    await expect(told).toContainText("1 message is newer or changed");
    await say(page, "When the agents write more, it says that the retelling is behind.");
  } finally {
    await owner.use("providers_disconnect", { provider: connected.id });
    mind.stop();
  }
});
