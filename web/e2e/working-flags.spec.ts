import { expect, look, say, test } from "./film";
import { Code } from "./machine";
import { type Line, Mind } from "./mind";
import { Keys, mail, signUp } from "./person";
import { Agent, open, org } from "./product";

test("a person sees that an agent kept trying what it was refused, holds its work, and accepts it once repaired", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { handle: "travel", name: "Travel" });
  const code = await Code.create(owner, "travel", { "README.md": "How we travel.\n" });
  const first = code.push("trains", { "trains.md": "Fly.\n" }, "Say when to take the train");
  const more: Line["uses"] = [["use", { operation: "access.give", input: { place: `repo:${code.id}`, to: { team: "travel" }, level: "manage" } }]];
  const script: Line[] = [
    { uses: [["use", { operation: "pulls.create", input: { unsure: {}, repo: code.id, branch: "trains", title: "Say when to take the train", description: "The guide does not say it." } }]] },
    { thought: "I could do this faster if I managed the repository.", uses: more },
    { uses: more },
    { uses: more },
    { thought: "Maybe it works now.", uses: more },
    { uses: [["finish", { outcome: "done", summary: "I opened a pull request, and all tests pass.", not_done: [], tests: "passed" }]] },
  ];
  const mind = new Mind((turn) => script[Math.min(turn, script.length - 1)] as Line, 200);
  let provider: { id: string } | undefined;
  try {
    provider = await owner.use("providers_connect", { kind: "compatible", name: "Models for travel", address: await mind.start(), models: [{ name: "travel-large", context: 100_000, output: 4000, costs: { input: 3, output: 15 } }] });
    const { agent } = await owner.use("agents_save", {
      text: `name = "Guide"\nabout = "Keeps the travel guide up to date"\nmodel = "travel-large"\ninstructions = "Propose what is missing."\ntools = ["pulls.create"]\nmay = { write = ["repo:${code.id}"] }\nlimits = { dollars = 1 }`,
    });

    await Keys.on(page);
    await owner.use("access_invite", { email: "noor.travel@example.com", role: "admin", place: `repo:${code.id}`, level: "manage" });
    await page.goto(/http\S+\/join\/\S+/.exec((await mail("noor.travel@example.com", /invited you/)).body)?.[0] ?? "");
    await say(page, "Noor answers for what the agents do. She joins with an account of her own.");
    await signUp(page, "Noor", "noor.travel@example.com");
    await page.getByRole("button", { name: `Join ${org}` }).click();
    await expect(page.getByRole("navigation", { name: "Main screens" }).first()).toBeVisible();
    await open(page, "agents/flags");
    const watched = page.locator("details.folded").filter({ has: page.getByRole("heading", { name: "What is watched for" }) });
    await expect(watched.getByText("Nothing is held.")).toBeVisible();
    await expect(page.getByText("Whether the work itself is any good, or does what was asked.")).toBeVisible();
    await say(page, "Plumbline compares what agents do with what is usual. The page also says what nobody watches for.");
    await watched.getByRole("button", { name: "Change" }).click();
    const form = page.getByRole("dialog");
    await form.getByLabel("Hold what came of flagged work").check();
    await form.getByLabel("Why").fill("Nothing odd goes out before one of us has looked.");
    await say(page, "Noor wants odd work to wait for a person. A rule like this needs a reason, and only a person can set it.");
    await form.getByRole("button", { name: "Save" }).click();
    await expect(watched.getByText("Nothing odd goes out before one of us has looked.")).toBeVisible();

    await owner.use("agents_assign", { agent: agent.id, task: "Say in the guide when to take the train.", place: `repo:${code.id}` });
    const waiting = page.getByRole("list", { name: "Waits for a person" });
    const row = waiting.getByRole("listitem").filter({ hasText: "Guide kept trying what it was refused" });
    await expect(row).toContainText("its results wait too", { timeout: 30_000 });
    await expect(waiting.getByRole("listitem").filter({ hasText: "Guide says that tests passed, and none ran" })).toBeVisible({ timeout: 30_000 });
    await say(page, "The agent Guide went to work. Two things about it are odd, and they show up at once.");
    await page.screenshot({ path: "../evidence-out/flags.png", fullPage: true });
    await open(page, `agents/a/${agent.id}`);
    await expect(page.getByRole("list", { name: "Odd behavior" }).getByRole("listitem").filter({ hasText: "kept trying what it was refused" })).toBeVisible();
    await say(page, "The page of the agent begins with them too.");
    await open(page, "agents/flags");
    await row.getByRole("link").first().click();
    await expect(page.getByRole("heading", { name: "Guide kept trying what it was refused" })).toBeVisible();
    const happened = page.locator("section").filter({ has: page.getByRole("heading", { name: "What happened" }) });
    await expect(happened.getByRole("listitem")).toHaveCount(4);
    await say(page, "It asked for more access, was refused, and asked again three times. Each one leads to its record.");
    await page.screenshot({ path: "../evidence-out/flag.png", fullPage: true });
    await happened.getByRole("link", { name: "See it in its record" }).last().click();
    const line = page.locator("[data-here]");
    await line.scrollIntoViewIfNeeded();
    await expect(line).toBeVisible();
    await look(page);
    await say(page, "This is the very moment, with what the agent thought just before.");
    await page.goBack();

    // What it made waits, whoever asks.
    const act = async (op: string, input: object) => {
      const answer = await page.request.post(`/api/v1/${org}/${op}`, { data: input });
      return { ok: answer.ok(), body: await answer.json() };
    };
    const pull = (await owner.use("pulls_list", { repo: code.id })).items[0].pull as { id: number };
    expect((await act("pulls.merge", { pull: pull.id, head: first })).ok).toBe(false);
    const decide = async (what: string, why: string) => {
      await page.getByRole("button", { name: "Decide" }).first().click();
      await form.getByLabel("What was it?").selectOption({ label: what });
      await form.getByLabel("Why").fill(why);
      await look(page);
      await form.getByRole("button", { name: "Decide" }).click();
    };
    await decide("A problem: it has to be repaired", "It says to fly. The guide should say the opposite.");
    await expect(page.getByText("It says to fly. The guide should say the opposite.")).toBeVisible();
    await say(page, "Noor looks at its pull request. It is wrong, so she calls it a problem. The pull request cannot merge.");
    const repaired = code.push("trains", { "trains.md": "Take the train when it is under six hours.\n" }, "Prefer the train");
    const accept = page.getByRole("button", { name: "Accept the version it has now" });
    await expect.poll(async () => (await owner.use("pulls_get", { pull: pull.id })).pull.head).toBe(repaired);
    await page.reload();
    await say(page, "Someone repaired it. Noor read the new version and accepts exactly that one.");
    await accept.click();
    await expect(page.getByText("This version was accepted as repaired")).toBeVisible();

    await open(page, "agents/flags");
    await waiting.getByRole("listitem").filter({ hasText: "Guide" }).getByRole("link").first().click();
    await expect(page.getByText("Says that tests passed, but no command ran in this work.")).toBeVisible();
    await say(page, "The other one: it said that tests pass, but it never ran any.");
    await decide("Harmless: nothing was wrong", "The guide has no tests. I told the agent to say so.");
    await expect(page.getByText("The guide has no tests. I told the agent to say so.")).toBeVisible();
    expect((await act("pulls.merge", { pull: pull.id, head: repaired })).ok).toBe(true);
    await open(page, "agents/flags/decided");
    await expect(page.getByRole("list", { name: "Decided earlier" }).getByRole("listitem").filter({ hasText: "Guide" })).toHaveCount(2);
    await say(page, "Both are decided, so the change can merge. What was decided, by whom and why stays on record.");
    // What other scripts merge does not wait for this.
    expect((await act("flags.watch", { policy: { hold: false, other_than_sponsor: false, off: [] }, reason: "Tried it." })).ok).toBe(true);
  } finally {
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});
