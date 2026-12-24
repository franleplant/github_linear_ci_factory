import { expect, look, say, test } from "./film";
import { Code } from "./machine";
import { type Line, Mind } from "./mind";
import { Keys, mail, signUp } from "./person";
import { Agent, open, org } from "./product";

const changes = [
  ["lights", "Say who turns the lights off"],
  ["parking", "Say where to park"],
  ["kitchen", "Forbid coffee"],
  ["heating", "Turn the heating off in winter"],
] as const;

test("a person sees what came of an agent's changes, and what a merged one cost", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { handle: "office", name: "Office" });
  const code = await Code.create(owner, "office-handbook", { "README.md": "How the office works.\n" });
  for (const [branch, title] of changes) code.push(branch, { [`${branch}.md`]: `${title}.\n` }, title);
  const script: Line[] = [
    { uses: changes.map(([branch, title]) => ["use", { operation: "pulls.create", input: { unsure: {}, repo: code.id, branch, title, description: `${title}.` } }]) },
    { uses: [["finish", { outcome: "done", summary: "I opened four pull requests for the handbook.", not_done: [] }]] },
  ];
  const mind = new Mind((turn) => script[Math.min(turn, script.length - 1)] as Line, 200);
  let provider: { id: string } | undefined;
  try {
    const costs = { input: 40, output: 200 };
    provider = await owner.use("providers_connect", { kind: "compatible", name: "Models for writing", address: await mind.start(), models: [{ name: "office-large", context: 100_000, output: 4000, costs }] });
    const { agent } = await owner.use("agents_save", {
      text: `name = "Writer"\nabout = "Keeps the handbook up to date"\nmodel = "office-large"\ninstructions = "Propose what is missing."\ntools = ["pulls.create"]\nmay = { write = ["repo:${code.id}"] }\nlimits = { dollars = 5 }`,
    });
    const work = await owner.use("workflows_save", {
      place: `repo:${code.id}`,
      text: `name = "Look after the handbook"\non = [{ by_hand = true }]\n[may]\nwrite = ["repo:${code.id}"]\n[[steps]]\nid = "write"\nagent = { agent = "Writer", task = "Propose what the handbook lacks." }`,
    });
    await owner.use("workflows_turn_on", { workflow: work.id });

    await Keys.on(page);
    await owner.use("access_invite", { email: "ida.office@example.com", role: "admin", place: `repo:${code.id}`, level: "manage" });
    await page.goto(/http\S+\/join\/\S+/.exec((await mail("ida.office@example.com", /invited you/)).body)?.[0] ?? "");
    await say(page, "Ida decides what goes into the handbook. She joins with an account of her own.");
    await signUp(page, "Ida", "ida.office@example.com");
    await page.getByRole("button", { name: `Join ${org}` }).click();
    await expect(page.getByRole("navigation", { name: "Main screens" }).first()).toBeVisible();
    await open(page, `agents/a/${agent.id}`);
    const part = page.locator("section").filter({ has: page.getByRole("heading", { name: "What came of its work" }) });
    await expect(part.getByText("It has made no changes to code in the last 12 weeks.")).toBeVisible();
    await expect(page.getByRole("listitem").filter({ hasText: "can change" })).toContainText("office");
    await part.scrollIntoViewIfNeeded();
    await say(page, "Writer looks after the office handbook. It has not begun, so there is nothing to judge.");

    await owner.use("workflows_start", { workflow: work.id });
    const shown = (name: string) => part.locator("dl.numbers > div").filter({ has: page.getByText(name, { exact: true }) }).locator("dd");
    await expect(shown("Merged")).toHaveText("0");
    const opened = async () => ((await owner.use("pulls_list", { repo: code.id })).items as { pull: { id: number; title: string; head: string } }[]).map((x) => x.pull);
    await expect.poll(async () => (await opened()).length).toBe(changes.length);
    await say(page, "It opened four pull requests. Now people decide about them.");

    // Ida decides, signed in as she is. The page is not reloaded.
    const all = await opened();
    const act = async (op: string, input: object) => {
      const answer = await page.request.post(`/api/v1/${org}/${op}`, { data: input });
      expect(answer.ok(), await answer.text()).toBe(true);
      return (await answer.json()).output;
    };
    const one = (n: number) => all.find((p) => p.title === changes[n]?.[1]) as { id: number; head: string };
    await act("pulls.merge", { pull: one(0).id, head: one(0).head });
    await expect(shown("Merged")).toHaveText("1");
    await act("pulls.merge", { pull: one(1).id, head: one(1).head });
    await act("pulls.merge", { pull: one(3).id, head: one(3).head });
    await expect(shown("Merged")).toHaveText("3");
    await say(page, "Ida merges three. The numbers follow at once.");
    await act("pulls.close", { pull: one(2).id });
    const back = await act("pulls.revert", { pull: one(3).id, reason: "It got cold." });
    await act("pulls.merge", { pull: back.pull.id, head: back.pull.head });
    await expect(shown("Merged")).toHaveText("2");
    await expect(shown("Taken back")).toHaveText("1");
    await expect(shown("Closed without merging")).toHaveText("1");
    await say(page, "One she closes. Another turns out to be wrong and is taken back, so it no longer counts as merged.");
    await expect(shown("Cost of a merged change")).toHaveText(/^\$0\.\d+$/);
    await expect(shown("Time people spent, about")).not.toHaveText("0");
    await say(page, "All that the agent spent is divided by the changes that stayed. People's time counts too.");
    await part.getByText("The latest changes").click();
    await expect(part.locator("ul.latest > li")).toHaveCount(4);
    await expect(part.locator("ul.latest > li").filter({ hasText: "Closed without merging" })).toHaveCount(1);
    await look(page);
    await page.screenshot({ path: "../evidence-out/agent-results.png", fullPage: true });
    await owner.use("workflows_pause", { workflow: work.id });
  } finally {
    // Agents of other scripts must not ask a model that is gone.
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});
