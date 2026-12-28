import { expect, say, test } from "./film";
import { Code } from "./machine";
import { member } from "./person";
import { Agent, asSam, open } from "./product";

test.use({ video: "off", full: false });

test("the record says which agents should ask before they merge, and one press and a reason follow it", async ({ browser, request }) => {
  test.slow();
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { handle: "letterpress", name: "Letterpress" });
  const code = await Code.create(boss, "type-press", { "serif.md": "Begun\n", "italic.md": "Begun\n" });
  const place = `repo:${code.id}`;
  const mara = await member(browser, "Mara Inkwell");
  for (const to of [place, "team:letterpress"]) await asSam(request, "access_give", { place: to, to: { member: mara.id }, level: "manage" });
  const [serif, italic] = [await Agent.at(request, "Serif setter", place), await Agent.at(request, "Italic setter", place)];
  for (const a of [serif, italic]) await asSam(request, "access_set_sponsor", { agent: a.id, sponsor: { member: mara.id } });
  let n = 0;
  const land = async (by: Agent, file: string, title: string, mergesItself: boolean): Promise<number> => {
    const tips = (await by.use("code_branches", { repo: code.id })).items as { name: string; commit: string }[];
    const branch = `type-${++n}`;
    await by.use("code_edit", { repo: code.id, from: tips.find((t) => t.name === "main")?.commit, new_branch: branch, message: title, changes: [{ do: "write", path: file, text: `${title}\n` }] });
    const { pull } = await by.use("pulls_create", { repo: code.id, branch, title, description: title, unsure: {} });
    await (mergesItself ? by : boss).use("pulls_merge", { pull: pull.id, head: pull.head });
    return pull.id;
  };
  const context = await browser.newContext();
  await context.addCookies(mara.cookies);
  const page = await context.newPage();

  // One asks first, and twenty of its changes went well. The other merges alone, and two of four went badly.
  await open(page, `agents/a/${serif.id}`);
  const may = page.locator("details.folded", { has: page.getByRole("heading", { name: "What it may do" }) });
  await may.getByRole("heading", { name: "What it may do" }).click();
  await may.getByRole("button", { name: "Have it ask first: Merge changes" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Have it ask" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  for (let i = 1; i <= 20; i++) await land(serif, "serif.md", `Cut serif letter ${i}`, false);
  await land(italic, "italic.md", "Lean the letters", true);
  const steep = await land(italic, "italic.md", "Lean the letters more", true);
  const back = (await boss.use("pulls_revert", { pull: steep, reason: "Nobody can read them." })).pull;
  await boss.use("pulls_merge", { pull: back.id, head: back.head });
  const narrow = await land(italic, "italic.md", "Set the letters closer", true);
  await land(italic, "italic.md", "Name the italics", true);
  const bug = await boss.use("tickets_create", { team: "letterpress", title: "Letters run into each other", type: "bug", unrelated: true });
  await boss.use("tickets_name_cause", { ticket: bug.id, pull: narrow });

  await expect(async () => {
    await open(page, "agents");
    await expect(page.getByText("The record speaks for a change in what 2 agents do alone.")).toBeVisible({ timeout: 3_000 });
  }).toPass({ timeout: 60_000 });
  await say(page, "Mara answers for two agents. Their record speaks for a change with both.");
  await page.getByRole("link", { name: "Decide" }).click();
  const step = page.locator(".alone-steps > details").filter({ hasText: "Merge changes" });
  const line = step.locator("summary");
  await expect(line).toContainText("2 to decide");
  await line.click();
  const speaks = step.getByRole("region", { name: "What the record speaks for" });
  await expect(speaks.getByRole("listitem").filter({ hasText: "Italic setter" })).toContainText("4 merged, 2 went badly");
  await expect(speaks.getByRole("link", { name: /Set the letters closer/ })).toBeVisible();
  await expect(speaks.getByRole("listitem").filter({ hasText: "Serif setter" })).toContainText("20 merged, none went badly");
  await speaks.getByRole("button", { name: "Go by the record" }).click();
  await expect(step.getByRole("checkbox", { name: "Italic setter" })).toBeChecked();
  await expect(step.getByRole("checkbox", { name: "Serif setter" })).not.toBeChecked();
  const save = step.getByRole("region", { name: "Save" });
  await expect(save).toContainText("1 more asks first and 1 decides alone from now on");
  await expect(save.getByLabel("Why")).toHaveValue("Italic setter: 4 merged, 2 went badly. Serif setter: 20 merged, none went badly.");
  await say(page, "One press follows the record. The numbers are the reason, and Mara can change both.");
  await save.getByRole("button", { name: "Save" }).click();
  await expect(line).toContainText("1 asks first");
  // What she just decided is not brought up again.
  await expect(line).not.toContainText("to decide");

  // It holds, and the page of the agent says what counted.
  await expect(land(italic, "italic.md", "Lean them less", true)).rejects.toThrow(/needs a person's approval.*2 went badly/s);
  await page.setViewportSize({ width: 320, height: 700 });
  await open(page, `agents/a/${italic.id}`);
  const came = page.getByRole("list", { name: "What came of its work" });
  await expect(came.getByRole("listitem").filter({ hasText: "Set the letters closer" })).toContainText("Brought a fault");
  await expect(came.getByRole("listitem").filter({ hasText: "Lean the letters more" })).toContainText("Taken back");
  await may.getByRole("heading", { name: "What it may do" }).click();
  await expect(may.getByRole("listitem").filter({ hasText: "Merge changes" })).toContainText("Asks first");
  await may.getByText("How its work turned out").click();
  await expect(may.getByText("After a person approved each one")).toBeVisible();
  await expect(may.getByText(/1 taken back, 1 brought a fault/)).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  await context.close();
});
