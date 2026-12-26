// What a reader and a leader of many agents need at hand: one review that says everything, the reviews
// of their team, and after a failure one line about it and the open work that has it in it
// (PR-10, PR-16, EV-18, MCP-5, TKT-13).
import { expect, test } from "./film";
import { Code, Machine } from "./machine";
import { Agent, asSam, open, signIn } from "./product";

test.use({ video: "off", full: false });

const lines = (what: string) => Array.from({ length: 12 }, (_, i) => `${what} ${i + 1}\n`).join("");

test("whoever reviews says everything at once, and a team's review waits for each of its members", async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Sundial makers", handle: "sundial-makers" });
  const una = await Agent.join(request, "Una of sundials", "sundial-makers");
  const code = await Code.create(boss, "sundials", { "readme.txt": "Sundials.\n" });
  await boss.use("access_give", { place: `repo:${code.id}`, to: { member: una.id }, level: "write" });
  await asSam(request, "code_set_rule", { repo: code.id, rule: { pattern: "main", push: "nobody", approvals: 1 }, reason: "Someone else looks at every change." });
  const by = { token: una.token, email: "una@example.com" };
  const { id: ticket } = await boss.use("tickets_create", { team: "sundial-makers", title: "Tell the time in winter", criteria: ["It works at noon."], unrelated: true });
  const { hold: { epoch } } = await una.use("tickets_claim", { ticket });
  await una.use("tickets_note", { ticket, epoch, progress: "Measured the shadow in December.", next: "Write the table and open a pull request." });
  await signIn(page);
  await open(page, `tickets/t/${ticket}`);
  await expect(page.getByText("Write the table and open a pull request.")).toBeVisible();

  code.push("winter", { "winter.txt": lines("shadow"), "hours.txt": lines("hour") }, "Tell the time in winter", undefined, by);
  const { pull } = await una.use("pulls_create", { repo: code.id, branch: "winter", title: "Tell the time in winter", description: "As the ticket asks.", closes: [ticket], unsure: {} });
  await una.use("pulls_ask_review", { pull: pull.id, who: [{ team: "sundial-makers" }] });

  // What was next is behind it now, and what is done is still said.
  await expect(page.getByText("Measured the shadow in December.")).toBeVisible();
  await expect(page.getByText("Write the table and open a pull request.")).toHaveCount(0);

  // It was asked of the team, and so of everyone in it. How much there is to read is beside it.
  await open(page, "pulls/review?repo=sundials");
  const row = page.getByRole("list", { name: "Pull requests" }).getByRole("listitem");
  await expect(row).toHaveCount(1);
  await expect(row).toContainText("+24");
  await row.getByRole("link", { name: "Tell the time in winter" }).click();

  await open(page, `pulls/${pull.id}/code`);
  const file = (path: string) => page.locator(`[id="file-${path}"]`);
  const waiting = page.getByRole("article", { name: "Comment that is not sent yet" });
  await file("winter.txt").getByRole("button", { name: "Line 3", exact: true }).last().click();
  await page.getByRole("textbox", { name: "Comment" }).fill("Is this in December?");
  await page.getByRole("button", { name: "Add to your review" }).click();
  await expect(waiting).toContainText("Is this in December?");
  await file("hours.txt").getByRole("button", { name: "Line 5", exact: true }).last().click();
  await page.getByRole("button", { name: "Suggest a change" }).click();
  await page.getByRole("textbox", { name: "What should be there instead" }).fill("noon\n");
  await page.getByRole("button", { name: "Add to your review" }).click();
  await expect(waiting).toHaveCount(2);
  await waiting.first().getByRole("button", { name: "Edit" }).click();
  await page.getByRole("textbox", { name: "Comment" }).fill("Which day is this?");
  await page.getByRole("button", { name: "Add to your review" }).click();
  await expect(waiting.filter({ hasText: "Which day is this?" })).toHaveCount(1);
  await expect(waiting).toHaveCount(2);
  // One is dropped, and taken back.
  await waiting.last().getByRole("button", { name: "Remove" }).click();
  await expect(waiting).toHaveCount(1);
  await page.getByRole("button", { name: "Undo" }).first().click();
  await expect(waiting).toHaveCount(2);
  expect((await una.use("pulls_threads", { pull: pull.id })).threads).toEqual([]);

  // They are remembered on every part of the page, also after it was closed, and lead back to their lines.
  await open(page, `pulls/${pull.id}`);
  await page.getByText("2 comments of yours are not sent yet").click();
  await expect(page.getByRole("link", { name: "winter.txt line 3" })).toBeVisible();
  await page.getByRole("button", { name: "Request changes" }).click();
  const dialog = page.getByRole("dialog", { name: "Request changes" });
  await expect(dialog.getByText("Your 2 comments on lines go with it.")).toBeVisible();
  // They say it all, so nothing else has to be written.
  await dialog.getByRole("button", { name: "Request changes" }).click();
  await expect(page.getByText("You asked for changes")).toBeVisible();
  await expect(page.getByText("not sent yet")).toHaveCount(0);
  const { threads } = await una.use("pulls_threads", { pull: pull.id });
  expect(threads.map((x: { on: { path: string; from: number } }) => `${x.on.path} ${x.on.from}`).sort()).toEqual(["hours.txt 5", "winter.txt 3"]);
  // Someone of the team has answered, so it waits for nobody else in it.
  await open(page, "pulls/review?repo=sundials");
  await expect(page.getByText("Nobody waits for your review.")).toBeVisible();
});

const taste = `name = "Ring it"
on = [{ event = "branch.moved", when = "event.data.branch == 'main'" }]

[[steps]]
id = "tone"
run = "grep -q 'tone = 2' bell.ts || { echo it sounds wrong; exit 1; }"
check = "tone"
`;

test("one failure is one line, and open work that has the bad change in it is named", async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Bell foundry", handle: "bell-foundry", visibility: "organization" });
  const code = await Code.create(boss, "bells", { "bell.ts": "export const tone = 2;\n", "readme.txt": "Bells.\n" });
  const caster = await Agent.at(request, "Hasty caster", `repo:${code.id}`);
  const tuner = await Agent.at(request, "Careful tuner", `repo:${code.id}`);
  const workflow = await boss.use("workflows_save", { place: `repo:${code.id}`, text: taste });
  await signIn(page);
  expect((await page.request.post("/api/v1/acme/workflows.turn_on", { data: { workflow: workflow.id } })).ok()).toBe(true);
  const machine = await Machine.attach(boss, code);
  const propose = async (who: Agent, branch: string, title: string, files: Record<string, string>) => {
    const at = (await boss.use("code_branches", { repo: code.id })).items.find((b: { name: string }) => b.name === "main").commit;
    code.fetch();
    const head = code.push(branch, files, title, at, { token: who.token, email: "bells@example.com" });
    const { pull } = await who.use("pulls_create", { repo: code.id, branch, title, description: "As it was asked.", unsure: {} });
    return { id: pull.id as number, head };
  };
  // Begun before the bad change, and so without it.
  await propose(tuner, "polish", "Polish the bell", { "bell.ts": "export const tone = 2; // Polished.\n" });
  const bad = await propose(caster, "deeper", "Cast a deeper bell", { "bell.ts": "export const tone = 9;\n" });
  await caster.use("pulls_merge", { pull: bad.id, head: bad.head });
  expect(await machine.work()).toBe(false);
  await propose(tuner, "engrave", "Engrave the deeper bell", { "bell.ts": "export const tone = 9; // Engraved.\n" });

  await open(page, "activity");
  // The check, the step and the run each say it. That is one line, and the rest is behind it.
  const failed = page.getByRole("list", { name: "Activity" }).locator(":scope > li").filter({ hasText: /tone failed|It failed|began to fail/ });
  await expect(failed).toHaveCount(1);
  await expect(failed).toContainText("Ring it");

  // What is noticed about open work follows a little later.
  await open(page, `pulls/${bad.id}`);
  await expect(page.getByText("1, of which 1 still open")).toBeVisible({ timeout: 20_000 });
  await page.getByRole("button", { name: "Revert", exact: true }).click();
  const form = page.getByRole("dialog", { name: "Revert" });
  await expect(form.getByText("One open pull request has it in it, and may no longer fit:")).toBeVisible();
  await expect(form.getByRole("link", { name: "Engrave the deeper bell" })).toBeVisible();
  await expect(form.getByRole("link", { name: "Polish the bell" })).toHaveCount(0);
});
