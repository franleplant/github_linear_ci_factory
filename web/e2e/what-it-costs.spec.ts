import { expect, look, say, test } from "./film";
import { Mind } from "./mind";
import { Agent, open, signIn } from "./product";

const filming = process.env.RECORD === "1";

// That something suddenly costs far more takes days to show, so crates/sim/tests/agents.rs tries it.
test("the page about usage says what each goal cost beside what came of it, and the goal says it too", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  const mind = new Mind(() => ({ uses: [["finish", { outcome: "done", summary: "The board is wiped." }]] }), filming ? 400 : 10);
  let provider: { id: string } | undefined;
  try {
    await owner.use("access_create_team", { handle: "chalk-room", name: "Chalk room" });
    provider = await owner.use("providers_connect", { kind: "compatible", name: "Models for the chalk room", address: await mind.start(), models: [{ name: "chalk-large", context: 100_000, output: 4000, costs: { input: 100, output: 500 } }] });
    const goal = await owner.use("projects_create", { name: "Clean boards by noon", teams: ["chalk-room"], state: "active" });
    const { agent } = await owner.use("agents_save", { text: `name = "Board wiper"\nabout = "Wipes the boards"\nmodel = "chalk-large"\ninstructions = "Wipe them."\ntools = ["tickets.*"]\nmay = { write = ["team:chalk-room"] }\nlimits = { dollars = 9 }` });
    const ticket = await owner.use("tickets_create", { team: "chalk-room", title: "Wipe the board in the hall", project: goal.id, unrelated: true });
    const run = await owner.use("agents_assign", { agent: agent.id, task: "Do what the ticket says.", about: `ticket:${ticket.id}` });
    await expect.poll(async () => (await owner.use("runs_get", { run: run.id })).run.state, { timeout: 60_000 }).toBe("succeeded");
    await owner.use("tickets_claim", { ticket: ticket.id });
    await owner.use("tickets_finish", { ticket: ticket.id, anyway: "Seen in the hall" });

    await signIn(page);
    await open(page, "workflows/usage?in=team:chalk-room");
    const row = page.getByRole("region", { name: "By goal" }).getByRole("row").filter({ hasText: "Clean boards by noon" });
    await expect(row.getByRole("cell").first()).toHaveText("1");
    await expect(row.getByRole("cell").last()).toHaveText(/^\$0\.\d+$/);
    await expect(page.getByText(/What each day cost, \$0\.\d+ at most/)).toBeVisible();
    await say(page, "Usage says which goal the money went to, and how many of its tickets were done.");
    await page.getByRole("button", { name: "Runs", exact: true }).click();
    await expect(page.getByText("Runs on each day, 1 at most")).toBeVisible();
    await row.getByRole("link").click();
    await expect(page.getByRole("heading", { level: 1, name: "Clean boards by noon" })).toBeVisible();
    await expect(page.getByText(/^\$0\.\d+ spent$/)).toBeVisible();
    await say(page, "The goal says what was spent on it in all.");
    await look(page);

    // Whoever looks at an agent sees what limits it, also when that was not set in its text.
    await owner.use("budgets_set", { budget: `agent:${agent.id}`, dollars: 2, days: 1 });
    await open(page, `agents/a/${agent.id}`);
    await expect(page.getByText("at most $2.00 each day")).toBeVisible();
  } finally {
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});
