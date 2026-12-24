import { expect, look, say, test } from "./film";
import { Mind } from "./mind";
import { Agent, open, signIn } from "./product";

const filming = process.env.RECORD === "1";

test("work with an agent on someone's machine goes on in Plumbline once they have read what goes along", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  const mind = new Mind(() => ({ uses: [["finish", { outcome: "done", summary: "The second half of the list is sorted too." }]] }), filming ? 1500 : 10);
  let provider: { id: string } | undefined;
  try {
    await owner.use("access_create_team", { handle: "attic", name: "Attic" });
    provider = await owner.use("providers_connect", { kind: "compatible", name: "Models for the attic", address: await mind.start(), models: [{ name: "attic-large", context: 100_000, output: 4000, costs: { input: 3, output: 15 } }] });
    await owner.use("agents_save", { text: `name = "Sorter"\nabout = "Sorts lists"\nmodel = "attic-large"\ninstructions = "Sort it."\ntools = ["tickets.*"]\nmay = { write = ["team:attic"] }\nlimits = { dollars = 1 }\n` });
    const ticket = await owner.use("tickets_create", { team: "attic", title: "Sort what is in the attic" });
    await owner.use("tickets_claim", { ticket: ticket.id });
    // What `plumbline send-work` sends. The key has a form that is known, and is made up.
    const key = `ghp_${"a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8"}`;
    const sent = await owner.use("moves_send", {
      agent: "Sorter",
      place: "team:attic",
      work: {
        next: "Sort the second half in the same way.",
        ticket: ticket.id,
        plan: [{ text: "Sort the first half", done: true }, { text: "Sort the second half" }],
        conversation: [
          { by: "person", text: "Sort the list by where the boxes stand." },
          { by: "tool", text: `boxes.txt: 40 lines\nTOKEN=${key}` },
          { by: "agent", text: "The first 20 lines are sorted. I am going on with the rest." },
        ],
      },
    });
    await signIn(page);
    await say(page, "Sam was working with an agent on a laptop, and has to leave. So Sam sent the work here from the command line.");
    await open(page, `agents/moved/${sent.id}`);
    await expect(page.getByText("Waits for you")).toBeVisible();
    await expect(page.getByText("The first 20 lines are sorted.")).toBeVisible();
    await expect(page.getByText("1 credential was taken out.")).toBeVisible();
    await expect(page.locator("#main")).not.toContainText(key);
    await say(page, "Nothing goes on yet. Here is the whole conversation, the plan, and the ticket that goes along. A key that stood in it is gone.");
    await page.screenshot({ path: "../evidence-out/moved.png", fullPage: true });
    await say(page, "It also says who will be able to read this from now on. Sam has read it, and agrees.");
    await page.getByRole("button", { name: "Go on here" }).click();
    await expect(page.getByText("Goes on here")).toBeVisible();
    await page.getByRole("link", { name: "See the run" }).click();
    await expect(page.getByText("The second half of the list is sorted too.").first()).toBeVisible({ timeout: 30_000 });
    await say(page, "The agent here went on where the other one stopped, and finished it.");
    await look(page);
  } finally {
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});
