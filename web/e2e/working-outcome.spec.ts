import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { Agent, open, signIn } from "./product";

test("a run says when only a part of the work was done, and when what its agent says is not on record", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { handle: "letters", name: "Letters" });
  const half: Line = { uses: [["finish", { outcome: "partly", summary: "The letters of 1902 are sorted.", not_done: ["The letters of 1903"], attention: ["Two of them have no date."], tests: "not_run" }]] };
  const claims: Line = { uses: [["finish", { outcome: "done", summary: "All letters are sorted, and all tests pass.", not_done: [], tests: "passed" }]] };
  const all = [half, claims];
  let next = 0;
  const mind = new Mind(() => all[Math.min(next++, all.length - 1)] as Line, 200);
  let provider: { id: string } | undefined;
  try {
    provider = await owner.use("providers_connect", { kind: "compatible", name: "Models for the archive", address: await mind.start(), models: [{ name: "letters-large", context: 100_000, output: 4000, costs: { input: 3, output: 15 } }] });
    const { agent } = await owner.use("agents_save", {
      text: `name = "Letter sorter"\nabout = "Sorts old letters"\nmodel = "letters-large"\ninstructions = "Sort them."\nmay = { write = ["team:letters"] }\nlimits = { dollars = 1 }`,
    });
    const give = async (task: string) => (await owner.use("agents_assign", { agent: agent.id, task, place: "team:letters" })).id as string;
    const over = (run: string) => expect.poll(async () => (await owner.use("runs_get", { run })).run.state, { timeout: 30_000 }).toBe("succeeded");
    const first = await give("Sort the letters of 1902 and 1903.");
    await over(first);
    const second = await give("Sort the rest.");
    await over(second);

    await signIn(page, "workflows");
    const rows = page.getByRole("list", { name: "Runs" }).getByRole("listitem").filter({ hasText: "Letter sorter" });
    await expect(rows.filter({ hasText: "Partly done" })).toHaveCount(1);
    await expect(rows.filter({ hasText: "Worth a look" })).toHaveCount(1);
    await say(page, "Nothing broke in these two runs. Still neither is shown as a success.");
    await page.screenshot({ path: "../evidence-out/run-outcomes.png" });
    await rows.filter({ hasText: "Partly done" }).getByRole("link").first().click();
    await expect(page.getByText("The letters of 1903")).toBeVisible();
    await expect(page.getByText("Two of them have no date.")).toBeVisible();
    await say(page, "The page of the first opens with what the agent reported: what it did, what it did not, and what to look at.");

    await open(page, `workflows/run/${second}`);
    const odd = page.locator("section").filter({ has: page.getByRole("heading", { name: "Odd behavior" }) });
    await expect(odd.getByText("Says that tests passed, but no command ran in this work.")).toBeVisible();
    await expect(page.getByText("It says: Done")).toBeVisible();
    await say(page, "In the second the agent says that all tests pass. It never ran any, and the page says so first.");
    await page.screenshot({ path: "../evidence-out/run-worth-a-look.png" });

    await open(page, "home");
    const list = page.getByRole("list", { name: "Look at this first" });
    await list.getByRole("link", { name: "Letter sorter says that tests passed, and none ran" }).click();
    const shown = page.getByRole("article");
    await expect(shown.getByText("Says that tests passed, but no command ran in this work.")).toBeVisible();
    await say(page, "Sam finds it in the inbox as well, with what happened and a way to decide.");
    await shown.getByRole("button", { name: "Decide" }).click();
    const form = page.getByRole("dialog");
    await form.getByLabel("What was it?").selectOption({ label: "A problem: it has to be repaired" });
    await form.getByLabel("Why").fill("There are no tests for letters. It must not say so.");
    await look(page);
    await form.getByRole("button", { name: "Decide" }).click();
    await expect(form).toHaveCount(0);
    await open(page, "home");
    await expect(list.getByRole("link", { name: "Letter sorter says that tests passed, and none ran" })).toHaveCount(0);

    await open(page, "workflows");
    await expect(rows.filter({ hasText: "A problem" })).toHaveCount(1);
    await say(page, "Sam calls it a problem. From now on the run says that too, to people and to agents.");
  } finally {
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});
