import { expect, look, say, test } from "./film";
import { Code, Machine } from "./machine";
import { Agent, asSam, open, signIn } from "./product";

const FILE = ".forge/workflows/taste.toml";
const taste = (command: string) => `
name = "Taste"
on = [{ event = "pull.tried" }]
[[steps]]
id = "taste"
run = "${command}"
check = "taste"
`;

test("an agent keeps its ticket while others look, and a change to a check is judged by the check it changes", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Jam", handle: "jam", visibility: "organization" });
  const dot = await Agent.join(request, "Dot", "jam");
  const code = await Code.create(boss, "jam", { "jam.txt": "plums, sugar\n", [FILE]: taste("grep -q sugar jam.txt") });
  await boss.use("access_give", { place: `repo:${code.id}`, to: { member: dot.id }, level: "write" });
  await asSam(request, "code_set_rule", { repo: code.id, rule: { pattern: "main", checks: ["taste"], approvals: 1, review: { agents: "always" } }, reason: "Nobody sells jam that was not tasted." });
  const machine = await Machine.attach(boss, code);
  const { id: ticket } = await boss.use("tickets_create", { team: "jam", title: "Make a jam without sugar" });
  await dot.use("tickets_claim", { ticket });

  await signIn(page);
  await open(page, `tickets/t/${ticket}`);
  const held = page.locator(".fact-list div", { hasText: "Held until" });
  await expect(held).toBeVisible();
  await expect(held).not.toContainText("No end");
  await say(page, "Dot, an agent, holds this ticket. If nothing is heard from it by the time under Details, someone else can take the ticket.");

  const by = { token: dot.token, email: "dot@example.com" };
  code.push("no-sugar", { "jam.txt": "plums, apple juice\n", [FILE]: taste("grep -q plums jam.txt") }, "Sweeten with apple juice, and taste for plums", undefined, by);
  const { pull } = await dot.use("pulls_create", { repo: code.id, branch: "no-sugar", title: "Sweeten with apple juice", description: "The check looked for sugar, so it changes as well.", closes: [ticket], unsure: { assumed: ["Apple juice does not count as sugar"] } });
  await machine.work();
  await machine.work();

  await open(page, `pulls/${pull.id}`);
  const needed = page.locator("#needed");
  await expect(needed).toContainText("This changes how changes are judged.");
  await expect(needed).toContainText("1 check did not pass: taste.");
  await say(page, "Dot's change also edits the check that judges it, so a person has to accept that.");
  await page.getByRole("link", { name: "Runs", exact: true }).click();
  await expect(page.getByText("taste (as changed)")).toBeVisible();
  await say(page, "Both versions of the check ran. Dot's passed. The one in force failed, and that is the one that counts.");
  await page.screenshot({ path: "../evidence-out/seen-rules-both.png", fullPage: true });
  await needed.getByRole("button", { name: "Accept change to rules" }).click();
  await page.getByRole("alertdialog").getByRole("button", { name: "Accept change to rules" }).click();
  await expect(needed).not.toContainText("did not pass");
  await expect(needed).not.toContainText("This changes how changes are judged.");
  await say(page, "Sam manages this repository and accepts the new check. Only a person can do that. Now Dot's version of it counts.");
  await page.screenshot({ path: "../evidence-out/seen-rules-accepted.png", fullPage: true });

  await open(page, `tickets/t/${ticket}`);
  await page.screenshot({ path: "../evidence-out/seen-rules-ticket.png", fullPage: true });
  await expect(held).toContainText("No end while its pull request waits on others");
  await say(page, "What is still missing is up to others. While Dot has nothing to do, its time stands still, and it keeps the ticket.");
  await look(page);
});

const label = `
name = "Print labels"
on = [{ event = "branch.moved", when = "event.data.branch == 'main'" }]
[[steps]]
id = "labels"
run = "cat labels.txt"
check = "labels"
reuse = ["labels.txt"]
`;

test("a step whose files did not change takes the result it had, and says where that is from", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  const code = await Code.create(boss, "labels", { "labels.txt": "Plum\nCherry\n" });
  const machine = await Machine.attach(boss, code);
  const { id: workflow } = await boss.use("workflows_save", { place: `repo:${code.id}`, text: label });
  await asSam(request, "workflows_turn_on", { workflow });
  code.push("main", { "labels.txt": "Plum\nCherry\nQuince\n" }, "Add quince");
  await machine.work();
  code.push("main", { "opening.txt": "From nine to five\n" }, "Say when we are open");
  const latest = async () => (await boss.use("runs_list", { workflow })).items as { id: string; state: string }[];
  await expect.poll(async () => (await latest()).filter((r) => r.state === "succeeded").length).toBe(2);

  await signIn(page);
  await open(page, `workflows/run/${(await latest())[0]?.id}`);
  await expect(page.getByText("Reused").first()).toBeVisible();
  await say(page, "This change did not touch the labels. So nothing ran again: the step took the result it had, and is marked as reused.");
  await page.getByRole("button", { name: /^labels/ }).click();
  await expect(page.getByText(/was used again, because nothing that it depends on had changed/)).toBeVisible();
  await page.screenshot({ path: "../evidence-out/seen-rules-reused.png", fullPage: true });
  await page.getByText(/was used again, because/).getByRole("link").click();
  await expect(page.getByText("Reused")).toHaveCount(0);
  await say(page, "One press leads to the run that did the work.");
  await look(page);
});
