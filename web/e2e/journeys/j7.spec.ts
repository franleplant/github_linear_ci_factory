import { expect, look, say, test } from "../film";
import { Agent, open, org, signIn } from "../product";
import { Runner, eventually, filming } from "./workshop";

const DUE = `const DAY = 24 * 60 * 60 * 1000;
/** When a book has to be back: three weeks after someone took it. */
export const due = (taken) => new Date(taken.getTime() + 21 * DAY);
`;
const TEST = `import assert from "node:assert/strict";
import { test } from "node:test";
import { due } from "../src/due.js";

test("a book is due after three weeks", () => {
  assert.equal(due(new Date("2026-03-02")).toISOString().slice(0, 10), "2026-03-23");
});
`;
const CHECK = `name = "Check"
about = "Tests the reading room"
on = [{ event = "pull.tried" }]

[[steps]]
id = "test"
name = "Test"
image = "mcr.microsoft.com/playwright:v1.65.2-noble"
run = """
mkdir -p out
node --test --test-reporter=spec --test-reporter-destination=stdout --test-reporter=junit --test-reporter-destination=out/tests.xml
"""
check = "test"
keep = [{ path = "out/tests.xml", format = "junit" }]
`;
const LATE = `
/** Whether a book is late. On its last day it is not. */
export const late = (taken, now) => now.getTime() >= due(taken).getTime() + DAY;
`;
const LATE_TEST = `
test("a book is late on the day after it was due, and not before", () => {
  const taken = new Date("2026-03-02");
  assert.equal(late(taken, new Date("2026-03-23T23:59:59Z")), false);
  assert.equal(late(taken, new Date("2026-03-24")), true);
});
`;

test("J7: an agent does everything a person can, through MCP", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Reading room", handle: "reading" });
  const iris = await Agent.join(request, "Iris", "reading");
  await boss.use("access_give", { place: "team:reading", to: { member: iris.id }, level: "manage" });
  const channel = (await boss.use("chat_create_channel", { name: "reading-room", purpose: "Books and readers", teams: ["reading"] })).id as string;
  await boss.use("chat_add_members", { channel, members: [iris.id] });
  const runner = await Runner.start(boss, "org");
  /** Time to see what changed, before the next thing does. */
  const think = () => (filming ? page.waitForTimeout(1500) : Promise.resolve());
  try {
    await signIn(page);
    await open(page, "code");
    await say(page, "Sam only watches. Everything that happens now is done by an agent, Iris, with nothing but MCP.");
    const { id: repo } = await iris.use("code_create", { name: "reading-room", description: "Who has which book" });
    await expect(page.getByRole("link", { name: "reading-room" }).first()).toBeVisible();
    await say(page, "Iris created a repository. It appeared while Sam was looking.");
    await page.getByRole("link", { name: "reading-room" }).first().click();
    const { commit } = await iris.use("code_edit", { repo, message: "Say when a book is due", changes: [{ do: "add", path: "src/due.js", text: DUE }, { do: "add", path: "test/due.test.js", text: TEST }, { do: "add", path: ".forge/workflows/check.toml", text: CHECK }, { do: "add", path: "package.json", text: '{ "type": "module" }\n' }] });
    await expect(page.getByRole("link", { name: "src" }).first()).toBeVisible();
    await say(page, "Its first files are there, with a test, and a workflow that runs it.");

    await open(page, "agents/rules");
    await think();
    await iris.use("rules_propose", { op: "code.set_rule", input: { repo, rule: { pattern: "main", push: "nobody", checks: ["test"] } }, reason: "Readers trust the dates. Nothing should change them untested." });
    const rule = page.getByRole("region", { name: "Branch main of reading-room" });
    await expect(rule).toContainText("Readers trust the dates.");
    await say(page, "Iris proposes a rule. An agent cannot decide that, so it waits for a person.");
    await rule.getByRole("button", { name: "Agree" }).click();
    await expect(rule).toHaveCount(0);
    await say(page, "Sam agrees. That is the only thing Sam does until the end.");

    await open(page, "tickets/reading/open");
    await think();
    const { names } = await iris.use("tickets_apply", {
      team: "reading",
      changes: [
        { create: { name: "late", title: "Say whether a book is late", criteria: ["A book is late from the day after it was due."] } },
        { create: { name: "remind", title: "Remind readers of late books", blocked_by: ["$late"] } },
        { create: { name: "fees", title: "Decide whether late books cost something", blocked_by: ["$late"] } },
      ],
    });
    for (const title of ["Say whether a book is late", "Remind readers of late books", "Decide whether late books cost something"]) await expect(page.getByText(title).first()).toBeVisible();
    await say(page, "It planned the work: three tickets, two of which wait on the first.");

    const { ticket } = await iris.use("tickets_claim_next", { team: "reading" });
    expect(ticket.id).toBe(names.late);
    await page.getByRole("link", { name: /Say whether a book is late/ }).first().click();
    await expect(page.getByText("Iris").first()).toBeVisible();
    await iris.use("code_edit", { repo, from: commit, new_branch: "late", message: "Say whether a book is late", changes: [{ do: "write", path: "src/due.js", text: DUE + LATE }, { do: "write", path: "test/due.test.js", text: TEST.replace("{ due }", "{ due, late }") + LATE_TEST }] });
    const { pull } = await iris.use("pulls_create", { unsure: {}, repo, branch: "late", title: "Say whether a book is late", description: "From the day after it was due. The test looks at the last second before.", closes: [ticket.id] });
    await say(page, "Iris took the first one, wrote it with a test, and opened a pull request.");
    await page.goto(`/${org}/pulls/${pull.id}`);
    await expect(page.getByRole("heading", { level: 1, name: "Say whether a book is late" })).toBeVisible();
    const state = async () => (await iris.use("pulls_checks", { pull: pull.id })).checks.map((c: { state: string }) => c.state).join();
    await eventually(state, 90).toBe("passed");
    await say(page, "A real machine tested it. The rule is met.");
    await iris.use("pulls_merge", { pull: pull.id, head: pull.head });
    await expect(page.getByText("Merged", { exact: true }).first()).toBeVisible();
    await say(page, "And Iris merged it. The page changed by itself.");

    await open(page, "agents");
    await think();
    const flow = await iris.use("workflows_save", {
      place: "team:reading",
      on: true,
      text: `name = "Tell readers what is new"\nabout = "Says in the channel what was merged"\non = [{ event = "pull.merged", place = "repo:${repo}" }]\nmay = { read = ["repo:${repo}"], write = ["channel:${channel}"] }\n[[steps]]\nid = "tell"\nname = "Tell the channel"\nact = { op = "chat.post", input = { conversation = "channel:${channel}", text = "New in the reading room: {{ event.subject }}" } }\n`,
    });
    await open(page, `agents/w/${flow.id}`);
    await expect(page.getByText("Tell the channel").first()).toBeVisible();
    await say(page, "Next, a workflow that tells people about each change. This is the same drawing that a person would make.");
    await look(page);

    await open(page, `chat/c/${channel}`);
    await page.getByRole("textbox", { name: "Write to reading-room" }).fill("@iris is a book late on the day it is due?");
    await page.keyboard.press("Enter");
    await say(page, "Sam asks a question, as one would ask a colleague.");
    const { items } = await iris.use("chat_mentions", {});
    const asked = items[0].found.message;
    expect(asked.text).toContain("is a book late");
    await iris.use("chat_post", { conversation: `thread:${asked.id}`, text: `No. It is late from the day after. That is tested in pull:${pull.id}.`, in_channel_too: true });
    await expect(page.getByText("It is late from the day after.").first()).toBeVisible();
    await say(page, "Iris answers, with a link to where it is shown.");
    await say(page, "In this film a script stood in for the model behind Iris. Every step went through MCP, and nothing else.");
  } finally {
    runner.stop();
  }
});
