import { expect, look, say, test } from "./film";
import { Machine } from "./stand-in";
import { Agent, open, signIn } from "./product";
import { Repository } from "./repository";

const checks = `name = "Check the shop"
about = "Builds the shop and runs its tests"
on = [{ by_hand = true }]

[[steps]]
id = "build"
name = "Build"
run = "make shop"

[[steps]]
id = "test"
name = "Tests"
run = "make test"
keep = [{ path = "results/*.xml", format = "junit" }]
matrix = { browser = ["chrome", "firefox"] }

[[steps]]
id = "tidy"
name = "Tidy up"
run = "make clean"
needs = []
cleanup = true
`;
const cases = (failing: string[]) =>
  `<testsuite name="shop">${["adds a product", "pays by card", "sends a receipt", "empties the basket"]
    .map((n, i) => `<testcase classname="checkout" name="${n}" file="tests/checkout.ts" time="${0.2 + i * 0.7}">${failing.includes(n) ? '<failure message="expected 200, got 502">at tests/checkout.ts:41</failure>' : ""}</testcase>`)
    .join("")}</testsuite>`;

test("a workflow is written with help, runs live, fails, and is run again from the failure", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  // A team of its own, so that the machine gets no work of other scripts.
  await owner.use("access_create_team", { name: "Storefront", handle: "storefront" });
  const machine = await Machine.attach(request, owner, "builder-1", "team:storefront");
  await signIn(page);
  await say(page, "Sam wants the shop to be built and tested by itself.");
  await page.getByRole("navigation", { name: "Areas" }).getByRole("link", { name: "Workflows" }).click();
  await open(page, "workflows/all?in=team:storefront");
  await page.getByRole("link", { name: "New workflow" }).click();
  const text = page.getByRole("textbox", { name: "The workflow as text" });
  await expect(page.getByText("No mistakes found")).toBeVisible();
  await say(page, "A workflow is text. Sam pastes one, with a mistake in it.");
  await text.fill(checks.replace('run = "make test"', 'run = "make test"\nneeds = ["biuld"]'));
  await expect(page.getByText("1 mistake")).toBeVisible();
  await expect(page.getByText("There is no step called biuld")).toBeVisible();
  await say(page, "The mistake is found before saving, and shown at the step it is in.");
  await text.fill(checks);
  await expect(page.getByText("No mistakes found")).toBeVisible();
  await page.getByRole("button", { name: "Save workflow" }).click();
  await expect(page.getByRole("heading", { name: "Check the shop" })).toBeVisible();
  await page.screenshot({ path: "../evidence-out/workflow-text.png" });

  await say(page, "Before it is turned on, Plumbline says in words what it will do.");
  await page.getByRole("button", { name: "Turn on" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Turn on" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await page.getByRole("button", { name: "Start" }).click();
  await expect(page.getByRole("heading", { name: "Steps" })).toBeVisible();

  const build = await machine.take();
  await say(page, "A machine took the first step. Its log appears as it is written.");
  await machine.say(build, "::group::Install 214 packages\nresolved lodash\nresolved react\n::endgroup::\nCompiling shop\n");
  await expect(page.getByText("Compiling shop")).toBeVisible();
  await machine.say(build, "\u001b[32m✓\u001b[0m built in 4.1 s\n");
  await expect(page.getByText("built in 4.1 s")).toBeVisible();
  await look(page);
  await machine.finish(build, true, { output: { size: 48213 } });

  await say(page, "The tests run in two browsers at once.");
  const first = await machine.take();
  await machine.say(first, "4 tests\nall passed\n");
  await machine.keep(first, "results/shop.xml", cases([]));
  await machine.finish(first, true);
  const second = await machine.take();
  await machine.say(second, `${Array.from({ length: 60 }, (_, i) => `GET /product/${i} 200`).join("\n")}\nerror: POST /pay answered 502\n1 test failed\n`);
  await machine.keep(second, "results/shop.xml", cases(["pays by card"]));
  await machine.finish(second, false, { note: "The command ended with 1.", by_command: true });
  const tidy = await machine.take();
  await machine.finish(tidy, true);

  await expect(page.getByRole("heading", { name: "Why it probably failed" })).toBeVisible();
  await expect(page.locator(".test").first()).toContainText("pays by card");
  await say(page, "One test failed. The page leads with the likely reason, and the log opens at the first error.");
  await expect(page.locator('.log-line[data-error="true"]').first()).toBeVisible();
  await page.screenshot({ path: "../evidence-out/run-failed.png", fullPage: true });
  await page.emulateMedia({ colorScheme: "dark" });
  await page.screenshot({ path: "../evidence-out/run-failed-dark.png" });
  await page.emulateMedia({ colorScheme: "light" });

  await page.getByRole("searchbox", { name: "Search this log" }).first().fill("product/1");
  await expect(page.getByText("lines with this text")).toBeVisible();
  await say(page, "Sam runs it again, only from what failed. What had succeeded is kept.");
  await page.getByRole("button", { name: "Run again from the failure" }).click();
  await expect(page.getByText("Run again by")).toBeVisible();
  const again = await machine.take();
  await machine.say(again, "4 tests\nall passed\n");
  await machine.keep(again, "results/shop.xml", cases([]));
  await machine.finish(again, true);
  await machine.finish(await machine.take(), true);
  await expect(page.locator(".facts").getByText("Succeeded")).toBeVisible();
  await say(page, "It passes now. The first run's record stays as it was, and this one links to it.");
  await page.screenshot({ path: "../evidence-out/run-again.png", fullPage: true });
});

const release = `name = "Release the shop"
about = "Goes to production, a tenth first"
on = [{ by_hand = true }]

[may]
deploy = ["production"]

[[steps]]
id = "out"
name = "The shop"
run = "./deploy.sh"
machines = "deploy"
deploy = { to = "production", parts = [10, 100], minutes = 30 }
`;
const RELEASE = ".forge/workflows/release.toml";

test("a deployment waits for approval, goes out in parts, and goes back", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  const repo = await Repository.create(owner, "boutique");
  const place = `repo:${repo.id}`;
  const machine = await Machine.attach(request, owner, "deployer", place, "deploy");
  await owner.use("targets_set", { place, name: "production", url: "https://shop.example", policy: { approvals: 1, own: true, branches: ["main"] } });
  const done = async (log: string) => {
    const step = await machine.take();
    await machine.say(step, log);
    await machine.finish(step, true);
  };
  repo.push("Open the shop", { [RELEASE]: release, "deploy.sh": "echo deploy" });
  const { items } = await owner.use("workflows_list", { place });
  const workflow = items[0].id;
  // Deploying is more than a workflow in the code may do by itself.
  const { files } = await owner.use("workflows_in_code", { repo: repo.id });
  if (files[0].waits) await owner.use("workflows_accept", { workflow, version: files[0].waits.version });

  await signIn(page);
  const deploy = async () => {
    await open(page, `workflows/w/${workflow}`);
    await page.getByRole("button", { name: "Start" }).click();
    await page.getByRole("link", { name: "The shop to production" }).click();
    await expect(page.locator(".facts").getByText("Waits for approval")).toBeVisible();
  };
  await deploy();
  await say(page, "A deployment to production. This target needs an approval, so nothing has happened yet.");
  await page.getByRole("button", { name: "Approve deployment" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Approve deployment" }).click();
  await done("deployed to 10%\n");
  await expect(page.locator(".facts").getByText("10% out")).toBeVisible();
  await say(page, "A tenth of the target has it. The rest follows in half an hour, or when Sam says so.");
  await page.screenshot({ path: "../evidence-out/deployment-part.png", fullPage: true });
  await page.getByRole("button", { name: "Promote deployment" }).click();
  await done("deployed to 100%\n");
  await expect(page.locator(".facts").getByText("Live")).toBeVisible();

  repo.push("Show prices with tax", { "prices.txt": "with tax" });
  await deploy();
  await say(page, "The next version waits for its own approval, and shows which commits it brings.");
  await expect(page.getByRole("heading", { name: "Brings 1 commit" })).toBeVisible();
  await page.getByRole("button", { name: "Approve deployment" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Approve deployment" }).click();
  await done("deployed to 10%\n");
  await expect(page.locator(".facts").getByText("10% out")).toBeVisible();
  await say(page, "Customers see wrong prices. Sam takes it back.");
  await page.getByRole("button", { name: "Roll back deployment" }).click();
  await page.getByRole("textbox", { name: "Reason" }).fill("Prices are wrong");
  await page.getByRole("dialog").getByRole("button", { name: "Roll back deployment" }).click();
  await done("restored the version before\n");
  await expect(page.locator(".facts").getByText("Rolled back")).toBeVisible();
  await say(page, "The version before is restored, and the reason stays with the deployment.");
  await page.screenshot({ path: "../evidence-out/deployment-back.png", fullPage: true });
  await open(page, "workflows/targets");
  await expect(page.getByRole("heading", { name: "production" })).toBeVisible();
  await page.screenshot({ path: "../evidence-out/targets.png", fullPage: true });
  // Left waiting, so that there is something to look at.
  await owner.use("workflows_start", { workflow });
});

test("a machine, a secret and a budget are added, and nobody can read the secret", async ({ page }) => {
  await signIn(page);
  await open(page, "workflows/machines");
  await page.getByRole("button", { name: "Attach machine" }).click();
  await page.getByRole("textbox", { name: "Name" }).fill("gpu-1");
  await page.getByRole("textbox", { name: "Group" }).fill("gpu");
  await page.getByRole("dialog").getByRole("button", { name: "Attach machine" }).click();
  await expect(page.getByText("RUNNER_KEY=")).toBeVisible();
  await page.getByRole("button", { name: "I have it" }).click();
  await expect(page.getByText("Never started").first()).toBeVisible();
  await page.screenshot({ path: "../evidence-out/machines.png" });

  await open(page, "workflows/secrets");
  await page.getByRole("button", { name: "New secret" }).click();
  await page.getByRole("textbox", { name: "Name" }).fill("PAYMENTS_KEY");
  await page.getByLabel("Value").fill("sk-very-secret");
  await page.getByRole("textbox", { name: "Only on these branches" }).fill("main");
  await page.getByRole("button", { name: "Save secret" }).click();
  await expect(page.getByText("PAYMENTS_KEY")).toBeVisible();
  await expect(page.getByText("Never used")).toBeVisible();
  expect(await page.content()).not.toContain("sk-very-secret");
  await page.screenshot({ path: "../evidence-out/secrets.png" });

  await open(page, "workflows/budgets");
  await page.getByRole("button", { name: "Set budget" }).click();
  await page.getByRole("spinbutton", { name: "Dollars" }).fill("200");
  await page.getByRole("dialog").getByRole("button", { name: "Set budget" }).click();
  await expect(page.getByText("of $200")).toBeVisible();
  await page.screenshot({ path: "../evidence-out/budgets.png" });
});
