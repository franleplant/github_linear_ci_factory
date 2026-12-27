// Evidence for a repository where nobody set anything up but the workflow that was proposed: its tests
// print what they always print (EV-13, EV-19, CI-7).
import { expect, test } from "./film";
import { Code, Machine } from "./machine";
import { Agent, asSam, open, signIn } from "./product";
test.use({ full: false });

test("a change shows the tests that it brings although nobody set up a report", async ({ page, request }) => {
  test.setTimeout(120000);
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Tea counters", handle: "tea-counters", visibility: "organization" });
  const code = await Code.create(boss, "tea-shipping", {
    "package.json": '{ "scripts": { "test": "node --test" } }\n',
    "cart.js": "exports.total = (lines) => lines.reduce((s, l) => s + l.price * l.count, 0);\nexports.shipping = () => 5;\n",
    "test/cart.test.js": 'const { test } = require("node:test");\nconst assert = require("node:assert");\nconst { total } = require("../cart");\ntest("adds up the lines", () => assert.equal(total([{ price: 2, count: 3 }]), 6));\n',
  });
  const p = await boss.use("workflows_propose", { repo: code.id });
  const { id } = await boss.use("workflows_save", { place: `repo:${code.id}`, text: p.text.replace(/\nimage = .*/, "").replace(/\nnpm install/, "") });
  await asSam(request, "workflows_turn_on", { workflow: id });
  const machine = await Machine.attach(boss, code);
  const agent = await Agent.join(request, "Leaf", "tea-counters");
  await boss.use("access_give", { place: `repo:${code.id}`, to: { member: agent.id }, level: "write" });
  const ticket = await boss.use("tickets_create", { team: "tea-counters", title: "Ship for free from 50", criteria: ["An order of 50 or more ships for free"], unrelated: true });
  await agent.use("tickets_claim", { ticket: ticket.id });
  const files = {
    "cart.js": "exports.total = (lines) => lines.reduce((s, l) => s + l.price * l.count, 0);\nexports.shipping = (sum) => (sum >= 50 ? 0 : 5);\n",
    "test/shipping.test.js": 'const { test } = require("node:test");\nconst assert = require("node:assert");\nconst { shipping } = require("../cart");\ntest("an order of 50 ships for free", () => assert.equal(shipping(50), 0));\ntest("an order of 49 pays 5", () => assert.equal(shipping(49), 5));\n',
  };
  code.push(`${ticket.id}-ship`, files, "Ship for free from 50", "origin/main", { token: agent.token, email: "leaf@tea.example" });
  const a = (await agent.use("pulls_create", { repo: code.id, branch: `${ticket.id}-ship`, title: "Ship for free from 50", description: "Orders of 50 or more cost nothing to ship.", closes: [ticket.id], unsure: {} })).pull;
  code.push("round-prices", { "cart.js": "exports.total = (lines) => Math.round(lines.reduce((s, l) => s + l.price * l.count, 0) * 100) / 100;\nexports.shipping = () => 5;\n", "test/round.test.js": 'const { test } = require("node:test");\nconst assert = require("node:assert");\nconst { total } = require("../cart");\ntest("rounds to cents", () => assert.equal(total([{ price: 0.1, count: 3 }]), 0.3));\n' }, "Round totals to cents");
  const h = (await asSam(request, "pulls_create", { repo: code.id, branch: "round-prices", title: "Round totals to cents", description: "0.1 three times was 0.30000000000000004.", unsure: {} })).output.pull;
  await machine.workOff();
  await signIn(page);

  await open(page, `pulls/${a.id}`);
  const tests = page.locator("#tests");
  await expect(page.getByText("2 tests that it brings pass.")).toBeVisible();
  await expect(tests.getByRole("link", { name: "an order of 50 ships for free" })).toBeVisible();
  await expect(tests).not.toContainText("adds up the lines");

  // Nobody has said which test shows the claim. One press does, and can be taken back.
  const claims = page.locator("#claims");
  await expect(claims).toContainText("No evidence");
  await claims.getByRole("button", { name: "an order of 50 ships for free" }).click();
  await expect(page.getByText("The claim is supported on this version.")).toBeVisible();
  await expect(claims).not.toContainText("No evidence");
  await page.getByRole("button", { name: /^Undo/ }).click();
  await expect(claims).toContainText("No evidence");

  // Whether they would notice that the change is missing.
  await tests.getByRole("button", { name: "Try the tests without the change" }).click();
  await expect(tests.getByRole("button", { name: "Try the tests without the change" })).toHaveCount(0);
  await machine.workOff();
  await expect(tests.getByText("Fails without the change")).toBeVisible();
  await expect(tests.getByText("Passes without the change")).toBeVisible();

  // A change by a person that claims nothing still says what its test did.
  await open(page, `pulls/${h.id}`);
  await expect(page.getByText("1 test that it brings passes.")).toBeVisible();
  await expect(tests.getByRole("link", { name: "rounds to cents" })).toBeVisible();

  // One that breaks something says which test, without anyone opening a log.
  const broken = 'const { test } = require("node:test");\nconst assert = require("node:assert");\nconst { total } = require("../cart");\ntest("rounds to cents", () => assert.equal(total([{ price: 0.1, count: 3 }]), 0.4));\n';
  code.push("round-prices", { "test/round.test.js": broken }, "Expect 40 cents", "origin/round-prices");
  await machine.workOff();
  await open(page, `pulls/${h.id}`);
  await expect(page.getByText("1 of its tests fails.")).toBeVisible();
  await expect(tests.getByText("Failed")).toBeVisible();
});
