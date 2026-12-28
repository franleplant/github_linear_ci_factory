import { expect, look, say, test } from "./film";
import { Code } from "./machine";
import { Agent, open, signIn } from "./product";

test("an agent's record speaks for more freedom, a person gives it, and bad results take it away again", { tag: "@film" }, async ({ page, request }) => {
  test.slow();
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { handle: "gazette", name: "Gazette" });
  const code = await Code.create(owner, "gazette", { "docs/notes.md": "Begun\n" });
  const place = `repo:${code.id}`;
  const wren = await Agent.at(request, "Wren", place);
  const propose = async (n: number) => {
    const tips = (await wren.use("code_branches", { repo: code.id })).items as { name: string; commit: string }[];
    const branch = `note-${n}`;
    await wren.use("code_edit", { repo: code.id, from: tips.find((t) => t.name === "main")?.commit, new_branch: branch, message: `Note ${n}`, changes: [{ do: "write", path: "docs/notes.md", text: `Note ${n}\n` }] });
    return (await wren.use("pulls_create", { repo: code.id, branch, title: `Note ${n}`, description: `Note ${n}`, unsure: {} })).pull as { id: number; head: string };
  };
  for (let n = 1; n <= 20; n++) {
    const pull = await propose(n);
    await owner.use("pulls_merge", { pull: pull.id, head: pull.head });
  }

  await signIn(page);
  await open(page, `agents/a/${wren.id}`);
  const row = page.getByRole("row").filter({ hasText: "Changes with a low risk" });
  await expect(row).toContainText("The record speaks for more", { timeout: 30_000 });
  await row.scrollIntoViewIfNeeded();
  await say(page, "Wren made 20 small changes, and none was taken back. So far, someone had to merge each of them.");
  await page.screenshot({ path: "../evidence-out/freedom.png", fullPage: true });
  await row.getByRole("button", { name: "Let these merge by themselves" }).click();
  const form = page.getByRole("dialog");
  await say(page, "Plumbline only offers this. Sam decides, and the reason is kept with the rule.");
  await form.getByRole("button", { name: "Let it" }).click();
  await expect(form).toHaveCount(0);
  await expect(row).toContainText("Holds");

  for (let n = 21; n <= 22; n++) {
    const pull = await propose(n);
    await expect.poll(async () => (await owner.use("pulls_get", { pull: pull.id })).pull.state, { timeout: 60_000 }).toBe("merged");
    const back = (await owner.use("pulls_revert", { pull: pull.id, reason: "The note is wrong." })).pull;
    await owner.use("pulls_merge", { pull: back.id, head: back.head });
  }
  await expect(row).toContainText("Does not hold any more", { timeout: 30_000 });
  await row.scrollIntoViewIfNeeded();
  await say(page, "Then two changes that it merged alone were wrong and had to be taken back. That took the freedom away, at once.");
  await page.screenshot({ path: "../evidence-out/freedom-lost.png", fullPage: true });
  await row.getByRole("button", { name: "Let it work alone again" }).click();
  await form.getByLabel("Why").fill("We found out why the notes were wrong");
  await say(page, "Time alone does not give it back. A person does, and says why.");
  await form.getByRole("button", { name: "Let it" }).click();
  await expect(row).toContainText("Holds");
  await look(page);
});
