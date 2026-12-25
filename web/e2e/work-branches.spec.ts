import { expect, say, test } from "./film";
import { Code } from "./machine";
import { Agent, open, signIn } from "./product";

test("a person sees which branches are done, and deletes all of them at once", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { handle: "coppice", name: "Coppice" });
  const code = await Code.create(owner, "coppice", { "trees.toml": "apple = 1\n" });
  const place = `repo:${code.id}`;
  const fern = await Agent.at(request, "Fern", place);
  const tips = async () => (await fern.use("code_branches", { repo: code.id })).items as { name: string; commit: string }[];
  const change = async (branch: string) =>
    fern.use("code_edit", { repo: code.id, from: (await tips()).find((x) => x.name === "main")?.commit, new_branch: branch, message: branch, changes: [{ do: "add", path: `${branch}.toml`, text: "n = 1\n" }] });
  const propose = async (branch: string, title: string) => {
    await change(branch);
    return (await fern.use("pulls_create", { repo: code.id, branch, title, description: title, unsure: {} })).pull as { id: number; head: string };
  };
  for (const [branch, title] of [["pears", "Plant pears"], ["plums", "Plant plums"]] as const) {
    const p = await propose(branch, title);
    await owner.use("pulls_merge", { pull: p.id, head: p.head });
  }
  const figs = await propose("figs", "Plant figs");
  await change("quinces");

  await signIn(page);
  await open(page, `code/coppice/branches`);
  const group = (name: string) => page.locator("section").filter({ has: page.getByRole("heading", { name }) });
  await expect(group("In use (2)").getByRole("listitem")).toHaveText([/^main/, /^figs.*Plant figs/]);
  await expect(group("Without an open pull request (1)").getByRole("listitem")).toHaveText([/^quinces/]);
  await expect(group("Done (2)").getByRole("listitem")).toHaveCount(2);
  await say(page, "What agents still work on is first. The branches at the end are done: everything on them has merged.");
  await page.screenshot({ path: "../evidence-out/branches-done.png", fullPage: true });
  await page.getByRole("button", { name: "Delete all 2" }).click();
  await expect(page.getByRole("heading", { name: /^Done/ })).toHaveCount(0);
  expect((await tips()).map((x) => x.name).sort()).toEqual(["figs", "main", "quinces"]);
  await say(page, "One click clears them away. What is open stays.");
  await page.getByRole("button", { name: "Undo" }).click();
  await expect(group("Done (2)")).toBeVisible();

  // The buttons beside each other fit on the narrowest screen too.
  const size = page.viewportSize();
  await page.setViewportSize({ width: 320, height: 640 });
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320);
  if (size) await page.setViewportSize(size);

  await page.getByRole("button", { name: "Delete them by themselves" }).click();
  await expect(page.getByRole("button", { name: "Delete them by themselves" })).toHaveCount(0);
  await owner.use("pulls_merge", { pull: figs.id, head: figs.head });
  await expect.poll(async () => (await tips()).map((x) => x.name)).not.toContain("figs");
  await expect(group("Done (2)")).toBeVisible();
  await say(page, "From now on, a branch goes by itself once it has merged. Those from before stay until someone deletes them.");
});
