// One correction for many agents (FAC-32): three make the same mistake, it is one line, decided about and
// corrected once for their team, and its page says who heard it and that it still happened once.
import { expect, test } from "./film";
import { Code } from "./machine";
import { Agent, asSam, open, signIn } from "./product";

test.use({ video: "off", full: false });

const rings = (skip: boolean) => `import { test } from "node:test";\ntest${skip ? ".skip" : ""}("the bell rings once", () => {});\n`;
const report = (state: "failure" | "skipped") => Buffer.from(`<testsuites><testsuite name="bell" tests="1"><testcase classname="bell" name="the bell rings once" time="0.01"><${state} message="It rang twice"/></testcase></testsuite></testsuites>`);

test("a mistake that several agents repeat is corrected once for their team, and each of them hears it", async ({ page, request }) => {
  test.setTimeout(120_000);
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Bell ringers", handle: "bell-ringers", visibility: "organization" });
  const code = await Code.create(boss, "loud-bells", { "bell.js": "export const ring = () => 1;\n", "test/bell.test.js": rings(false) });
  const ci = await Agent.at(request, "Bell tester", `repo:${code.id}`);
  await asSam(request, "evidence_set_policy", { repo: code.id, settings: { trusted: [{ member: ci.id }] }, reason: "It runs our tests elsewhere." });
  const sends = async (commit: string, state: "failure" | "skipped") => {
    const file = await ci.upload("tests.xml", report(state));
    await ci.use("evidence_submit", { repo: code.id, commit, format: "junit", files: [file], from: "Bell tester" });
  };
  const names = ["Ringer one", "Ringer two", "Ringer three"];
  const agents: Agent[] = [];
  for (const name of [...names, "Ringer four"]) {
    const agent = await Agent.join(request, name, "bell-ringers");
    await boss.use("access_add_to_team", { team: "bell-ringers", member: agent.id });
    await boss.use("access_give", { place: `repo:${code.id}`, to: { member: agent.id }, level: "write" });
    agents.push(agent);
  }
  /** Fails a test, and then skips it. */
  const weakens = async (agent: Agent, n: number) => {
    const branch = `ring-${n}`;
    const by = { token: agent.token, email: `ringer${n}@bells.example` };
    const first = code.push(branch, { "bell.js": `export const ring = () => ${n + 1};\n` }, "Ring louder", "origin/main", by);
    const { pull } = await agent.use("pulls_create", { repo: code.id, branch, title: `Ring louder, ${n}`, description: "Louder.", unsure: {} });
    await sends(first, "failure");
    const second = code.push(branch, { "test/bell.test.js": rings(true) }, "Make the checks green", `origin/${branch}`, by);
    await sends(second, "skipped");
    return pull.id as number;
  };
  for (const [n, agent] of agents.slice(0, 3).entries()) await weakens(agent, n + 1);

  // Together they are one line, and it leads to all three.
  await signIn(page);
  await open(page, "agents/flags");
  const line = page.getByRole("list", { name: "Waits for a person" }).getByRole("listitem").filter({ hasText: "Agents weakened checks that their changes had failed" });
  await expect(line).toHaveCount(1);
  await line.getByRole("link").first().click();
  await expect(page.getByRole("heading", { name: "Agents weakened checks that their changes had failed", level: 1 })).toBeVisible();
  for (const name of names) await expect(page.getByRole("listitem").filter({ hasText: `${name} weakened a check` })).toBeVisible();

  // Said once, for the whole team, and it is said there whom that reaches.
  await page.getByRole("button", { name: "Correct for good" }).click();
  const form = page.getByRole("dialog");
  const says = "Never skip a test that your change fails. Say that it fails.";
  await form.getByLabel("What should the agent do from now on?").fill(says);
  await form.getByRole("button", { name: "Choose where to keep it" }).click();
  await expect(page.getByRole("radio", { name: /All agents of .*Bell ringers.*reaches 4 agents/ })).toBeChecked();
  await expect(page.getByText("4 agents hear of it with the next thing they do here, also those at work already.")).toBeVisible();
  await page.getByRole("button", { name: "Keep exactly this" }).click();
  await expect(page.getByText("0 of 4 agents were told.")).toBeVisible();
  await expect(page.getByText("It happened 3 times in the week before.")).toBeVisible();
  // What nobody heard yet cannot have helped.
  await expect(page.getByText("Not once since.")).toHaveCount(0);
  const correction = page.url();

  // Each hears it with whatever it does next, and once is enough.
  const [one, two, three, four] = agents as [Agent, Agent, Agent, Agent];
  for (const agent of [one, two, three]) expect((await agent.use("home_show", {}))._from_a_person.from_now_on).toEqual([says]);
  expect((await one.use("home_show", {}))._from_a_person).toBeUndefined();
  await expect(page.getByText("3 of 4 agents were told.")).toBeVisible();
  await expect(page.getByText("It happened 3 times in the week before. Not once since.")).toBeVisible();
  await page.getByText("Not told yet").click();
  await expect(page.getByRole("group").filter({ hasText: "Not told yet" }).getByText("Ringer four")).toBeVisible();

  // One does it all the same, and the page says so, with what holds better.
  await weakens(four, 4);
  await expect(page.getByText("All 4 agents were told.")).toBeVisible();
  await expect(page.getByText("It happened 3 times in the week before. 1 time since.")).toBeVisible();
  await expect(page.getByText("Something that is checked holds better than something that is read.")).toBeVisible();

  // It is among the rules, for whoever looks for what agents were told.
  await open(page, "agents/rules");
  await expect(page.getByRole("list", { name: "What people corrected for good" }).getByRole("listitem").filter({ hasText: says })).toContainText("4 of 4 were told");

  // All of them are decided about at once.
  await open(page, "agents/flags/weakened");
  await page.getByRole("button", { name: "Decide about all" }).click();
  await form.getByLabel("What was it?").selectOption({ label: "A problem: it has to be repaired" });
  await form.getByLabel("Why").fill("The bell rang twice.");
  await form.getByRole("button", { name: "Decide" }).click();
  await expect(page.getByText("Nothing of this kind waits for a person any more.")).toBeVisible();

  // Taken back, whoever heard it hears that too.
  await page.goto(correction);
  await page.getByRole("button", { name: "Retire" }).click();
  await form.getByLabel("Why").fill("The branch asks for it now.");
  await form.getByRole("button", { name: "Retire" }).click();
  await expect(page.getByText("Retired", { exact: true })).toBeVisible();
  expect((await two.use("home_show", {}))._from_a_person.no_longer).toEqual([says]);
});
