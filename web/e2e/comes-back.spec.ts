// Work that was sent back: the agent that made it goes on by itself, whoever asked hears if nothing came of it, and a
// change that left out one of their comments is not let go with the small ones.
import { expect, test } from "./film";
import { Code } from "./machine";
import { type Line, Mind } from "./mind";
import { member } from "./person";
import { Agent, open } from "./product";

test.use({ video: "off", full: false });

test("whoever sends work back sees what came of it", async ({ browser, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { handle: "sloe-yard", name: "Sloe yard", visibility: "organization" });
  const ida = await member(browser, "Ida Sloe");
  await boss.use("access_give", { place: "team:sloe-yard", to: { member: ida.id }, level: "manage" });
  const code = await Code.create(boss, "sloe-pages", { "jam.md": "Jam\n" });
  await boss.use("access_give", { place: `repo:${code.id}`, to: { member: ida.id }, level: "manage" });
  const ticket = async (title: string) => (await boss.use("tickets_create", { team: "sloe-yard", title, unrelated: true })).id as string;

  // One elsewhere, which answers one of two comments.
  const far = await Agent.join(request, "Sloe far", "sloe-yard");
  await boss.use("access_give", { place: `repo:${code.id}`, to: { member: far.id }, level: "write" });
  const hours = await ticket("Say when we open");
  await far.use("tickets_claim", { ticket: hours });
  const mine = { token: far.token, email: "sloe@example.com" };
  const first = code.push(`${hours}-page`, { "hours.md": "Hours\n\nOpen at seven.\n\nClosed.\n" }, "Hours", "origin/main", mine);
  const { pull: late } = await far.use("pulls_create", { repo: code.id, branch: `${hours}-page`, title: "Say when we open", description: "As asked.", closes: [hours], unsure: {} });

  // One that Plumbline runs. Asked again, it first changes nothing.
  const jam = await ticket("Name the jams");
  const branch = `${jam}-jams`;
  const head = code.push(branch, { "jam.md": "Jam\n\nSloe.\n" }, "Name the jams");
  const use = (operation: string, input: object): Line => ({ uses: [["use", { operation, input }]] });
  const end = (summary: string): Line => ({ uses: [["finish", { outcome: "done", summary, not_done: [], tests: "not_run" }]] });
  let asked = 0;
  let pull = 0;
  const mind = new Mind((turn, messages): Line => {
    const all = JSON.stringify(messages);
    if (all.includes("Changes were asked for on")) {
      if (turn === 0) asked++;
      if (asked === 1) return end("I see no other jam.");
      return turn === 0 ? use("code.edit", { repo: code.id, branch, from: head, message: "Name them all", changes: [{ do: "write", path: "jam.md", text: "Jam\n\nSloe and damson.\n" }] }) : end("Both are there.");
    }
    if (turn === 0) return use("pulls.create", { repo: code.id, branch, title: "Name the jams", description: "As asked.", closes: [jam], unsure: {} });
    pull ||= Number(/"id\\*":(\d+)/.exec(JSON.stringify(messages.at(-1)))?.[1] ?? 0);
    if (turn === 1) return use("evidence.add_claim", { on: `pull:${pull}`, text: "They are named." });
    const claim = /"id\\*":\\*"([a-z0-9-]+)/.exec(JSON.stringify(messages.at(-1)))?.[1];
    if (turn === 2) return use("evidence.not_shown", { on: `pull:${pull}`, claim, why: "No check reads the file." });
    if (turn === 3) return use("pulls.ask_review", { pull, who: [{ member: ida.id }] });
    return end("They are named.");
  });
  let provider: { id: string } | undefined;
  try {
    provider = await boss.use("providers_connect", { kind: "compatible", name: "Sloe models", key: "the-model-key", address: await mind.start(), models: [{ name: "sloe-large", context: 100_000, output: 4000, costs: { input: 3, output: 15 } }] });
    const context = await browser.newContext({ viewport: { width: 1280, height: 1000 } });
    await context.addCookies(ida.cookies);
    const page = await context.newPage();
    const api = async (op: string, data: object) => {
      const r = await page.request.post(`/api/v1/acme/${op}`, { data });
      expect(r.ok(), await r.text()).toBe(true);
      return (await r.json()).output;
    };
    const text = `name = "Sloe writer"\nabout = "Writes."\nmodel = "sloe-large"\ninstructions = "Help."\ntools = ["tickets.*", "pulls.*", "evidence.*", "code.*"]\nmay = { write = ["team:sloe-yard", "repo:${code.id}"] }`;
    const agent = (await api("agents.save", { text })).agent.id;
    await api("tickets.give", { ticket: jam, agent });
    const state = async () => {
      const { given } = await api("tickets.get", { ticket: jam });
      return given?.run ? (await api("runs.get", { run: given.run })).run.state : "none";
    };
    await expect.poll(state, { timeout: 30_000 }).toBe("succeeded");

    await open(page, `pulls/${pull}`);
    await page.getByRole("button", { name: "Request changes" }).first().click();
    await page.getByRole("dialog").getByRole("textbox").first().fill("There is damson jam too.");
    await page.getByRole("dialog").getByRole("button", { name: "Request changes" }).click();
    await expect(page.getByText("Its agent stopped without a new version")).toBeVisible({ timeout: 30_000 });
    await open(page, "home");
    await page.getByRole("link", { name: "Name the jams" }).first().click();
    await expect(page.getByText("The agent stopped, and there is nothing new in the change.")).toBeVisible();
    await expect(page.getByText("I see no other jam.")).toBeVisible();
    await page.getByRole("button", { name: "Ask again" }).click();
    await expect.poll(async () => (await api("pulls.get", { pull })).pull.versions, { timeout: 30_000 }).toBe(2);

    const on = (from: number) => ({ path: "hours.md", side: "after", from, to: from, head: first });
    await api("pulls.request_changes", { pull: late.id, head: first, text: "Two things.", comments: [{ on: on(3), text: "We open at eight." }, { on: on(5), text: "Say on which days." }] });
    code.push(`${hours}-page`, { "hours.md": "Hours\n\nOpen at eight.\n\nClosed.\n" }, "Eight", first, mine);
    await expect.poll(async () => (await api("pulls.get", { pull: late.id })).asked_before?.untouched?.length).toBe(1);

    await open(page, "pulls/review");
    await expect(page.getByRole("listitem").filter({ hasText: "Say when we open" })).toContainText("1 of your comments not answered");
    await open(page, "pulls/review/together");
    await expect(page.getByRole("article", { name: "Name the jams" })).toContainText("There is damson jam too.");
    await expect(page.getByRole("article", { name: "Say when we open" })).toHaveCount(0);

    await open(page, `pulls/${late.id}`);
    await page.getByRole("link", { name: "1 of your comments not answered" }).click();
    await expect(page.getByText("Say on which days.")).toBeVisible();
    await expect(page).toHaveURL(/conversation#comment-/);

    // With an answer below each comment it can go with the small ones, beside the words it was asked with.
    const [left] = (await api("pulls.get", { pull: late.id })).asked_before.untouched;
    await far.use("chat_post", { conversation: `thread:${left}`, text: "Closed on Sundays is on the door already." });
    await open(page, "pulls/review/together");
    await expect(page.getByRole("article", { name: "Say when we open" })).toContainText("Two things.");
  } finally {
    if (provider) await boss.use("providers_disconnect", { provider: provider.id });
    await mind.stop();
  }
});
