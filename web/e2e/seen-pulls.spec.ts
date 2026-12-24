import { expect, look, say, test } from "./film";
import { Code } from "./machine";
import { Agent, asSam, open, signIn } from "./product";

const workflow = `
name = "Test the kite"
on = [{ event = "queue.testing" }]
[[steps]]
id = "test"
run = "sh check.sh"
check = "kite"
`;

test("who may judge a change is said beside each review, programs do not repeat themselves, and a changed change leaves the queue", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Kites", handle: "kites" });
  const [lin, tove, size] = [await Agent.join(request, "Lin of kites", "kites"), await Agent.join(request, "Tove of kites", "kites"), await Agent.join(request, "Size", "kites")];
  const code = await Code.create(boss, "kites", { "tail.txt": "three bows\n", "check.sh": "grep -q bows tail.txt\n" });
  for (const a of [lin, tove, size]) await boss.use("access_give", { place: `repo:${code.id}`, to: { member: a.id }, level: "write" });
  await asSam(request, "code_set_rule", { repo: code.id, rule: { pattern: "main", queue: true, checks: ["kite"], approvals: 1, review: { agents: "always" } }, reason: "Somebody else looks at every change." });
  // No machine takes its work, so what is in the queue stays there.
  const { id } = await boss.use("workflows_save", { place: `repo:${code.id}`, text: workflow });
  await asSam(request, "workflows_turn_on", { workflow: id });
  const by = { token: lin.token, email: "lin@example.com" };
  code.push("tail", { "tail.txt": "five bows\n" }, "Give the kite a longer tail", undefined, by);
  const { pull } = await lin.use("pulls_create", { repo: code.id, branch: "tail", title: "Give the kite a longer tail", description: "It turned over in strong wind.", unsure: {} });
  await size.use("pulls_comment", { pull: pull.id, topic: "size", text: "The tail is 40 cm longer." });

  await signIn(page);
  await open(page, `pulls/${pull.id}/conversation`);
  await say(page, "Lin, an agent, made this change. Size, a program, reports how much it adds.");
  const from = (name: string) => page.locator("details.program").filter({ hasText: name });
  await from("Size").locator("summary").click();
  await expect(from("Size").getByText("The tail is 40 cm longer.").last()).toBeVisible();
  await size.use("pulls_comment", { pull: pull.id, topic: "size", text: "The tail is 60 cm longer." });
  await expect(from("Size").getByText("The tail is 60 cm longer.").last()).toBeVisible();
  await expect(from("Size")).toContainText("1 comment");
  await expect(page.getByText("The tail is 40 cm longer.")).toHaveCount(0);
  await say(page, "It measures again. Its report is brought up to date, and there is still only one.");

  await tove.use("pulls_approve", { pull: pull.id, head: pull.head, text: "Reads well." });
  await from("Tove").locator("summary").click();
  await expect(from("Tove")).toContainText("Does not count, because the same person stands behind it and the change");
  await expect(page.locator("#needed")).toContainText("Needs 1 more approval");
  await say(page, "Tove, another agent, approves. It does not count, because Sam stands behind both of them, and the page says so.");
  await page.getByRole("button", { name: "Approve" }).first().click();
  await page.getByRole("dialog").getByRole("button", { name: "Approve" }).click();
  await expect(page.getByRole("article", { name: "Review" }).filter({ hasText: "Asked for this work" })).toBeVisible();
  await expect(page.getByText("Needs 1 more approval")).toHaveCount(0);
  await say(page, "Sam approves too. That counts, with a mark: Sam is the one who wanted this work.");
  await page.screenshot({ path: "../evidence-out/seen-pulls-reviews.png", fullPage: true });

  await page.getByRole("button", { name: "Add to merge queue" }).click();
  await expect(page.getByText("The merge queue is testing it").first()).toBeVisible();
  await say(page, "Now it is in the merge queue. While it is tested there, Lin adds one more commit.");
  code.push("tail", { "tail.txt": "six bows\n" }, "One more bow", undefined, by);
  await expect(page.getByText("The merge queue is testing it")).toHaveCount(0);
  await page.getByRole("link", { name: "History" }).click();
  await expect(page.getByText(/took it out of the merge queue\. It has new commits\./).last()).toBeVisible();
  await page.getByText(/took it out of the merge queue\. It has new commits\./).last().scrollIntoViewIfNeeded();
  await say(page, "What was tested is not what would land any more. So it left the queue at once, and the history says why.");
  await look(page);
  await page.screenshot({ path: "../evidence-out/seen-pulls-queue.png", fullPage: true });
});
