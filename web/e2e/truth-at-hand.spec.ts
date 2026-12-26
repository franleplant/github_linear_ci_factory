// Whether what an agent says about its work is true, for someone who does not read code: which test would
// pass without the change, how far a proof goes, and asking for better proof (EV-2, EV-4, EV-7, EV-22).
import { expect, test } from "./film";
import { Code, Machine } from "./machine";
import { Agent, asSam, open, signIn } from "./product";

test.use({ video: "off", full: false });

const flow = `name = "Kites"
on = [{ event = "branch.moved" }]

[[steps]]
id = "flown"
run = "node --test --test-reporter=junit --test-reporter-destination=tests.xml; code=$?; [ ! -f wind.json ] || cp wind.json said.json; exit $code"
check = "flown"
keep = [{ path = "tests.xml", format = "junit" }, { path = "said.json", format = "evidence" }]
`;
const checks = (body: string, from = "") => `import { test } from "node:test";\nimport assert from "node:assert/strict";\n${from}\n${body}\n`;
const lifts = "export const lift = (wind, area) => wind * area;\n";

test("a test that passes without the change is told from one that notices, and better proof is asked for at once", async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Kite riggers", handle: "kite-riggers", visibility: "organization" });
  const code = await Code.create(boss, "calm-kites", { "package.json": '{ "type": "module" }\n', "lift.js": lifts, "weigh.js": lifts });
  const { id } = await boss.use("workflows_save", { place: `repo:${code.id}`, text: flow });
  await asSam(request, "workflows_turn_on", { workflow: id });
  const machine = await Machine.attach(boss, code);

  const propose = async (name: string, title: string, criterion: string, files: Record<string, string>, check: string) => {
    const agent = await Agent.join(request, name, "kite-riggers");
    await boss.use("access_give", { place: `repo:${code.id}`, to: { member: agent.id }, level: "write" });
    const ticket = await boss.use("tickets_create", { team: "kite-riggers", title, criteria: [criterion], unrelated: true });
    await agent.use("tickets_claim", { ticket: ticket.id });
    const branch = `${ticket.id}-kite`;
    code.push(branch, files, title, "origin/main", { token: agent.token, email: `${name.split(" ")[0]?.toLowerCase()}@kites.example` });
    const { pull } = await agent.use("pulls_create", { repo: code.id, branch, title, description: "As it was asked.", closes: [ticket.id], unsure: {} });
    await machine.work();
    // Said again in the same words, it is still one claim.
    const claim = await agent.use("evidence_add_claim", { on: `pull:${pull.id}`, text: `${criterion}.` });
    return { agent, pull: pull.id as number, claim: claim.id as string, link: () => agent.use("evidence_link", { repo: code.id, claim: claim.id, check, reading: criterion }) };
  };
  const calm = await propose(
    "Calm rigger", "Stay down without wind", "Without wind no kite goes up",
    { "lift.js": lifts.replace("wind * area", "Math.max(0, wind) * area"), "test/calm.test.js": checks('test("no wind, no lift", () => assert.equal(lift(0, 2), 0));', 'import { lift } from "../lift.js";') },
    "JUnit/no wind, no lift",
  );
  const heavy = await propose(
    "Heavy rigger", "Weigh the kite", "A heavy kite stays down",
    {
      "weigh.js": "export const lift = (wind, area, weight = 0) => Math.max(0, wind * area - weight);\n",
      "test/heavy.test.js": checks('test("weight pulls down", () => assert.equal(lift(2, 2, 5), 0));', 'import { lift } from "../weigh.js";'),
      "wind.json": JSON.stringify({ evidence: 1, tool: "wind model", results: [{ name: "never up in a calm", kind: "model_checker", ended: "passed", statement: "up implies wind", states: 9, limits: ["2 kites"] }] }),
    },
    "JUnit/weight pulls down",
  );

  // The agent learns on its own Now that nothing shows its claim yet, before it asks anyone.
  const needs = async (who: Agent) => JSON.stringify((await who.use("home_show", {})).needs);
  await expect.poll(() => needs(calm.agent)).toContain(`pull:${calm.pull}`);
  await calm.link();
  await heavy.link();
  await expect.poll(() => needs(calm.agent)).not.toContain(`pull:${calm.pull}`);

  // Both look equally well tested, until someone tries the tests without the change.
  await signIn(page);
  const claims = page.locator("#claims").getByRole("listitem");
  const look = async (pull: number) => {
    await open(page, `pulls/${pull}`);
    await expect(claims).toHaveCount(1);
    await expect(claims).toContainText("Tested");
    await expect(claims).toContainText("Nobody confirmed that it fits");
    await claims.locator("summary").first().click();
    await claims.getByRole("button", { name: "Try the tests without the change" }).click();
    await expect(claims.locator("summary").first()).toContainText("Being tried");
    await machine.work();
  };
  await look(heavy.pull);
  await expect(claims.getByText("It fails without the change")).toBeVisible();
  await look(calm.pull);
  await expect(claims.locator("summary").first()).toContainText("Passes without the change");
  await expect(page.getByText("Its test passes without the change too, so it shows nothing.")).toBeVisible();
  await expect.poll(() => needs(calm.agent)).toContain(`pull:${calm.pull}`);
  // The list says it of the one that needs a look, and nothing of the other.
  await open(page, "pulls");
  await expect(page.getByRole("listitem").filter({ hasText: "Stay down without wind" })).toContainText("Its test passes without the change too");
  await expect(page.getByRole("listitem").filter({ hasText: "Weigh the kite" })).not.toContainText("claim");

  // Better proof is two presses away, with who and why filled in.
  await open(page, `pulls/${calm.pull}`);
  await claims.locator("summary").first().click();
  await claims.getByRole("button", { name: "Ask for better evidence" }).click();
  const form = page.getByRole("dialog", { name: "Ask for stronger evidence" });
  await expect(form.getByLabel("Who should supply it")).toHaveValue(calm.agent.id);
  await expect(form.getByLabel("What is missing")).toHaveValue(/passes without the change/);
  await form.getByRole("button", { name: "Ask for stronger evidence" }).click();
  await expect(claims).toContainText("asks for this to be at least tested");
  await expect.poll(async () => JSON.stringify(await calm.agent.use("inbox_list", {}))).toContain("evidence");

  // How far a proof goes stands on its line, with nothing opened.
  const model = await heavy.agent.use("evidence_add_claim", { on: `pull:${heavy.pull}`, text: "Nothing flies in a calm" });
  await heavy.agent.use("evidence_link", { repo: code.id, claim: model.id, check: "wind model/never up in a calm", reading: "Up only with wind." });
  await open(page, `pulls/${heavy.pull}`);
  const proof = claims.filter({ hasText: "Nothing flies in a calm" }).locator("summary").first();
  await expect(proof).toContainText("never up in a calm");
  await expect(proof).toContainText("Within: 2 kites");
  code.remove();
});
