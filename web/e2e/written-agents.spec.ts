import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { Agent, open, signIn } from "./product";

const filming = process.env.RECORD === "1";
const agent = (more: string) => `name = "Release writer"
about = "Writes down what changed"
tools = ["tickets.list", "tickets.get"]
instructions = """
Read what was finished. Say what changed for the people who use the product, in plain words.
${more}"""

[may]
read = ["team:words"]

[limits]
dollars = 1
`;
const workflow = (event: string) => `name = "Weekly news"
on = [{ schedule = "0 9 * * 5", zone = "UTC" }]

[may]
read = ["team:words"]

[limits]
dollars = 1

[[steps]]
id = "write"
name = "Write the news"
agent = { agent = "${event}", task = "Write down what was finished this week." }
`;
const propose = (text: string, about: string): Line => ({ uses: [["propose", { text, about }]] });

test("a person says what they want, and gets an agent and a workflow to look at before saving", { tag: "@film" }, async ({ page, request }) => {
  // It answers by what it was asked for. The first agent it writes has a mistake, which it is told.
  const mind = new Mind(
    (turn, messages) => {
      const all = JSON.stringify(messages);
      if (all.includes("Mondays instead")) return propose(workflow("Release writer").replace("* * 5", "* * 1"), "It starts on Mondays now.");
      if (all.includes("every Friday")) return propose(workflow("Release writer"), "Every Friday at nine, Release writer sums up the week.");
      if (all.includes("Thank whoever")) return propose(agent("Thank whoever helped.\n"), "It now thanks people too.");
      return propose(turn === 0 ? agent("").replace("tickets.list", "tickets.lost") : agent(""), "It reads finished tickets in Words and writes down what changed. It can change nothing.");
    },
    filming ? 4000 : 800,
  );
  const address = await mind.start();
  const owner = Agent.owner(request);
  let connected: { id: string } | undefined;
  try {
    await owner.use("access_create_team", { handle: "words", name: "Words" });
    connected = await owner.use("providers_connect", { kind: "compatible", name: "Writers", address, key: "a-key-that-is-sealed", uses: ["agents", "drafts"], models: [{ name: "writer-large", context: 200_000, output: 16_000, costs: { input: 1, output: 5 } }] });
    const pick = async () => {
      // It is asked only where there is a choice, and appears when the models have arrived.
      const { items } = await owner.use("providers_list", {});
      if (items.flatMap((x: { models: unknown[] }) => x.models).length > 1) await page.getByLabel("Model that writes it").selectOption("writer-large");
    };

    await signIn(page);
    await open(page, "agents/new");
    await say(page, "Sam wants an agent, and simply says what it should do.");
    const describe = page.getByRole("region", { name: "Describe it" });
    await describe.getByLabel("Say what it should do").fill("Write down what our team Words finished, for the people who use the product.");
    await pick();
    await describe.getByRole("button", { name: "Write it" }).click();
    await expect(describe.getByText(/is writing it/)).toBeVisible();
    await say(page, "A model writes it. Plumbline checks each version, and sends mistakes back.");
    await expect(describe.getByText("It can change nothing.")).toBeVisible({ timeout: filming ? 60_000 : 15_000 });
    await expect(page.getByLabel("Name", { exact: true })).toHaveValue("Release writer");
    expect(JSON.stringify(mind.heard.at(-1)?.messages)).toContain("tickets.lost");
    await page.screenshot({ path: "../evidence-out/described-agent.png", fullPage: true });
    await say(page, "It is in the form now, like something typed. Nothing is saved yet.");
    await look(page);

    await describe.getByLabel("Say what should change").fill("Thank whoever helped.");
    await pick();
    await describe.getByRole("button", { name: "Change it" }).click();
    await expect(page.getByLabel("Instructions")).toHaveValue(/Thank whoever helped/, { timeout: filming ? 60_000 : 15_000 });
    await say(page, "It can be changed the same way, and put back.");
    await describe.getByRole("button", { name: "Put back what was there" }).click();
    await expect(page.getByLabel("Instructions")).not.toHaveValue(/Thank whoever helped/);
    await page.getByRole("button", { name: "Create agent" }).click();
    await expect(page.getByRole("heading", { name: "Release writer" })).toBeVisible();

    await open(page, "workflows/new");
    await say(page, "A workflow goes the same way.");
    await page.getByRole("button", { name: /^Belongs to/ }).click();
    await page.getByRole("menuitem", { name: "Words" }).click();
    await expect(page.getByText("Belongs to Words")).toBeVisible();
    await describe.getByLabel("Say what it should do").fill("Have Release writer sum up the week every Friday.");
    await pick();
    await describe.getByRole("button", { name: "Write it" }).click();
    await expect(page.getByRole("button", { name: /Write the news/ }).first()).toBeVisible({ timeout: filming ? 60_000 : 15_000 });
    await expect(page.getByText("No mistakes")).toBeVisible();
    await page.screenshot({ path: "../evidence-out/described-workflow.png", fullPage: true });
    await say(page, "Here it is as a drawing. Every step can still be changed by hand.");
    await look(page);
    await page.getByRole("button", { name: "Save workflow" }).click();
    await expect(page.getByRole("button", { name: "Turn on" })).toBeVisible();
    await say(page, "And it does nothing until Sam turns it on.");

    const made = (await owner.use("workflows_list", { place: "team:words" })).items.find((w: { name: string }) => w.name === "Weekly news");
    await open(page, `workflows/w/${made?.id}/text`);
    await page.getByText("Say it in your own words").click();
    await describe.getByLabel("Say what should change").fill("Start on Mondays instead.");
    await pick();
    await describe.getByRole("button", { name: "Change it" }).click();
    await expect(describe.getByText("It starts on Mondays now.")).toBeVisible({ timeout: filming ? 60_000 : 15_000 });
    await page.getByRole("button", { name: "Text", exact: true }).click();
    await expect(page.getByRole("textbox", { name: "The workflow as text" })).toContainText("0 9 * * 1");
    await page.screenshot({ path: "../evidence-out/described-change.png", fullPage: true });
    await say(page, "Its page takes changes the same three ways: drawn, written, or said.");
    await page.getByRole("button", { name: "Save workflow" }).click();
    await expect(page.getByText("Saved as version 2")).toBeVisible();
  } finally {
    if (connected) await owner.use("providers_disconnect", { provider: connected.id });
    mind.stop();
  }
});
