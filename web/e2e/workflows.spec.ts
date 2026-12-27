import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import type { Locator, Page } from "@playwright/test";
import { expect, look, say, test } from "./film";
import { Machine } from "./stand-in";
import { Agent, goTo, inPerson, open, signIn, asSam, joinAs } from "./product";
import { Repository } from "./repository";

/** A workflow is a drawing first, and text for whoever prefers that. */
const asText = (page: Page) => page.getByRole("button", { name: "Text", exact: true }).click();
/** As a person does it. `fill` selects the text behind the editor's back, which may draw itself again before the new text comes. */
async function rewrite(editor: Locator, to: string) {
  await editor.click();
  await editor.press("ControlOrMeta+a");
  await editor.page().keyboard.insertText(to);
}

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
  await goTo(page, "Workflows");
  await open(page, "workflows/all?in=team:storefront");
  await page.getByRole("link", { name: "New workflow" }).click();
  await page.getByRole("button", { name: "Say hello" }).click();
  await asText(page);
  const text = page.getByRole("textbox", { name: "The workflow as text" });
  await expect(page.getByText("No mistakes found")).toBeVisible();
  await say(page, "A workflow is a drawing, or text. Sam pastes one, with a mistake in it.");
  await rewrite(text, checks.replace('run = "make test"', 'run = "make test"\nneeds = ["biuld"]'));
  await expect(page.getByText("1 mistake")).toBeVisible();
  await expect(page.getByText("There is no step called biuld")).toBeVisible();
  await say(page, "The mistake is found before saving, and shown at the step it is in.");
  await rewrite(text, checks);
  await expect(page.getByText("No mistakes found")).toBeVisible();
  await page.getByRole("button", { name: "Save workflow" }).click();
  await expect(page.getByRole("heading", { name: "Check the shop" })).toBeVisible();
  await page.screenshot({ path: "../evidence-out/workflow-text.png" });

  await say(page, "Before it is turned on, Plumbline says in words what it will do.");
  await page.getByRole("button", { name: "Turn on" }).click();
  await expect(page.getByRole("dialog")).toContainText("Reach nothing on the network");
  await look(page);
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
  await expect(page.getByText("resolved react")).toBeHidden();
  await page.getByText("Install 214 packages").click();
  await expect(page.getByText("resolved react")).toBeVisible();
  await page.getByRole("button", { name: "Copy link to line 3" }).click();
  await expect(page.getByText("Link copied")).toBeVisible();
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
  if (files[0].waits) await inPerson(page, "workflows_accept", { workflow, version: files[0].waits.version });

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
  await expect(page.getByRole("heading", { name: "production boutique" })).toBeVisible();
  await page.screenshot({ path: "../evidence-out/targets.png", fullPage: true });
  // Left waiting, so that scripts after this one have something to look at. A film would end with it.
  if (process.env.RECORD !== "1") await owner.use("workflows_start", { workflow });
});

test("a machine, a secret and a budget are added, and nobody can read the secret", async ({ page }) => {
  await signIn(page);
  // An address with nothing behind it says so.
  await open(page, "workflows/runs/none");
  await expect(page.getByText("There is nothing at this address.")).toBeVisible();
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

test("a step asks for a kind of machine, and hears at once if there is none", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  const repo = await Repository.create(owner, "lighthouse");
  const place = `repo:${repo.id}`;
  const arm = await Machine.attach(request, owner, "arm-1", place);
  await arm.is("linux", "arm64", 8, 16);
  const render = await Machine.attach(request, owner, "render-1", place, "graphics");
  await render.is("linux", "x86_64", 16, 64, true);
  const step = (id: string, name: string, machines: string) => `[[steps]]
id = "${id}"
name = "${name}"
run = "make ${id}"
machines = "${machines}"
`;
  const text = `name = "Build the lamp"
on = [{ by_hand = true }]
may = { directly = ["graphics"] }

${step("board", "For the lamp itself", "linux-arm64")}
${step("picture", "The picture on the box", "graphics")}
${step("installer", "The program for Windows", "windows-x86_64")}`;
  const { id: workflow } = await owner.use("workflows_save", { place, text });

  await signIn(page);
  await open(page, `workflows/machines?in=${place}`);
  await say(page, "Each machine says what it is: its system, its processor, and how large it is.");
  await expect(page.getByText("linux-arm64")).toBeVisible();
  await expect(page.getByText("16 processors, 64 GB")).toBeVisible();
  await say(page, "A container cannot reach a graphics processor. So the second one runs commands directly, as a Mac or Windows does.");
  await expect(page.getByText("No containers")).toHaveCount(1);
  await page.getByRole("button", { name: "Attach machine" }).click();
  await page.getByRole("dialog").getByLabel("Name").fill("mac-1");
  await page.getByRole("dialog").getByRole("button", { name: "Attach machine" }).click();
  const start = page.getByRole("alertdialog", { name: "Start the runner on it" });
  await expect(start.getByText("Every step gets a container of its own there.")).toBeVisible();
  await say(page, "A Mac is attached like any other machine, with one command.");
  await start.getByLabel("Its system").selectOption("Windows");
  await expect(start.getByText(/^\$env:RUNNER_KEY="[0-9a-f]{64}"; runner start --server/)).toBeVisible();
  await start.getByLabel("Its system").selectOption("macOS");
  await expect(start.getByText(/^RUNNER_KEY=[0-9a-f]{64} runner start --server/)).toBeVisible();
  await expect(start.getByText(/Give it a user of its own/)).toBeVisible();
  await page.screenshot({ path: "../evidence-out/attach-a-mac.png" });
  await look(page);
  await start.getByRole("button", { name: "I have it" }).click();
  await page.screenshot({ path: "../evidence-out/kinds-of-machine.png" });

  await open(page, `workflows/w/${workflow}/text`);
  await asText(page);
  await say(page, "A step names the kind it needs. That can be one of these, or a group of your own.");
  await expect(page.getByText("windows-x86_64").first()).toBeVisible();
  await open(page, `workflows/w/${workflow}`);
  await say(page, "Nothing shuts a command in there. So a person has to allow it, and is told so in words.");
  await page.getByRole("button", { name: "Turn on" }).click();
  const asked = page.getByRole("dialog");
  await expect(asked.getByText("Run commands directly on graphics machines, where they can reach anything, and nothing shuts them in")).toBeVisible();
  await page.screenshot({ path: "../evidence-out/directly-on-a-machine.png" });
  await look(page);
  await asked.getByRole("button", { name: "Turn on" }).click();
  await expect(asked).toBeHidden();
  const { id: run } = await owner.use("workflows_start", { workflow });
  await open(page, `workflows/run/${run}`);
  for (const machine of [arm, render]) {
    const took = await machine.take();
    await machine.say(took, "done\n");
    await look(page);
    await machine.finish(took, true);
  }
  await expect(page.locator(".facts").getByText("Failed")).toBeVisible();
  await say(page, "Nobody here has Windows. The step does not wait for a machine that will never come. It says so, and what there is.");
  await expect(page.getByText(/No machine here is windows-x86_64\. There is .*linux-arm64.*Attach one/).first()).toBeVisible();
  await page.screenshot({ path: "../evidence-out/no-such-machine.png", fullPage: true });
});

const shop = (price: string) => `<!doctype html><html lang="en"><title>The shop</title><meta name="viewport" content="width=device-width">
<style>body{font:18px system-ui;margin:0;background:#fbf6ee;color:#2b2118}header{padding:28px 48px;background:#2b2118;color:#fbf6ee;font-size:26px;font-weight:700}main{padding:48px;display:flex;gap:28px}section{background:#fff;padding:28px;border-radius:14px;width:220px;box-shadow:0 2px 12px #0001}b{display:block;font-size:22px;margin:8px 0}button{font:inherit;background:#c2532d;color:#fff;border:0;border-radius:8px;padding:10px 18px;margin-top:14px}</style>
<header>The shop</header><main>${["Teapot", "Two cups", "Tray"].map((n) => `<section>${n}<b>${price}</b><button>Add to basket</button></section>`).join("")}</main></html>`;

test("a change is tried in a preview, and a failure is looked into in a terminal", { tag: "@film" }, async ({ page, request, playwright }) => {
  const owner = Agent.owner(request);
  const repo = await Repository.create(owner, "storefront");
  const place = `repo:${repo.id}`;
  const machine = await Machine.attach(request, owner, "previewer", place, "try");
  const asked: (string | undefined)[] = [];
  const stranger = await playwright.request.newContext({ baseURL: process.env.E2E_URL ?? "" });
  const program = createServer((r, a) => {
    asked.push(r.headers.cookie);
    a.setHeader("content-type", "text/html").end(shop("14.50 with tax"));
  });
  await new Promise<void>((r) => program.listen(0, "127.0.0.1", r));
  const { port } = program.address() as AddressInfo;
  const commit = repo.push("Show prices with tax", { "prices.txt": "with tax" });
  const text = `name = "Try the storefront"
on = [{ by_hand = true }]

[[steps]]
id = "test"
name = "Tests"
run = "make test"
machines = "try"

[[steps]]
id = "show"
name = "Storefront"
run = "make serve"
machines = "try"
preview = { port = 3000, hours = 4 }
needs = []
`;
  const { id: workflow } = await owner.use("workflows_save", { place, text });
  await owner.use("workflows_turn_on", { workflow });
  const { id: run } = await owner.use("workflows_start", { workflow, contents: { repo: repo.id, commit } });

  await signIn(page);
  await open(page, `workflows/run/${run}`);
  const tests = await machine.take();
  const show = await machine.take(tests);
  await machine.say(show, "Serving the shop at port 3000\n");
  await machine.serve(show, port);
  await say(page, "One step of this run shows the change itself, running on a machine.");
  await page.getByRole("button", { name: /Storefront/ }).click();
  await page.getByRole("link", { name: /Storefront/ }).click();
  await expect(page.locator(".facts").getByText("Open")).toBeVisible();
  await page.screenshot({ path: "../evidence-out/preview.png", fullPage: true });
  await say(page, "Whoever may see it can open it. It has an address of its own, apart from Plumbline.");
  const link = page.getByRole("link", { name: "Open preview" });
  await expect(link).toHaveAttribute("target", "_blank");
  // In the same tab, so that a recording shows it.
  await page.goto((await link.getAttribute("href")) ?? "");
  await expect(page.getByText("14.50 with tax").first()).toBeVisible();
  expect(new URL(page.url()).hostname).toMatch(/^\w+-\w+\.localhost$/);
  // The program that serves it learns nothing that lets it act as whoever looks.
  expect(asked.every((c) => !c)).toBe(true);
  await page.screenshot({ path: "../evidence-out/preview-itself.png" });
  await look(page);
  // Nobody else gets in with its address alone.
  const refused = await stranger.get("/", { headers: { host: new URL(page.url()).host }, maxRedirects: 0 });
  expect(refused.status()).toBe(303);
  await open(page, `workflows/run/${run}`);

  await machine.say(tests, "error: cannot read prices.txt\n");
  await machine.finish(tests, false, { note: "The command ended with code 1.", by_command: true });
  await expect(page.locator(".facts").getByText("Failed")).toBeVisible();
  await say(page, "The tests fail, but only there. Sam opens a terminal in the same environment.");
  await page.getByRole("button", { name: "Open terminal" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Open terminal" }).click();
  const inside = await machine.take(show);
  const prompt = "\u001b[32m/work\u001b[0m # ";
  await machine.terminal(inside, `error: cannot read prices.txt\r\n\r\nThe step's command ended with code 1.\r\n${prompt}`, (c) => (c.startsWith("ls") ? "-rw-------  1 1000  1000  9 prices.txt\r\n" : "") + prompt);
  const screen = page.getByRole("textbox", { name: "Terminal of Tests" });
  await expect(page.getByText("The step's command ended with code 1.").first()).toBeVisible();
  await screen.pressSequentially("ls -ln prices.txt", { delay: 40 });
  await screen.press("Enter");
  await expect(page.getByText("1000 9 prices.txt").first()).toBeVisible();
  await machine.say(inside, `error: cannot read prices.txt\n\nThe step's command ended with code 1.\n${prompt}ls -ln prices.txt\n-rw-------  1 1000  1000  9 prices.txt\n`);
  await say(page, "The file belongs to another user there. That explains it.");
  await page.screenshot({ path: "../evidence-out/terminal.png", fullPage: true });
  await page.emulateMedia({ colorScheme: "dark" });
  await page.screenshot({ path: "../evidence-out/terminal-dark.png" });
  await page.emulateMedia({ colorScheme: "light" });
  // A keyboard can leave it again.
  await screen.press("F6");
  await expect(screen).not.toBeFocused();
  await page.getByRole("button", { name: "Close terminal" }).click();
  await expect(page.locator(".facts").getByText("Closed")).toBeVisible();
  await expect(page.getByText("Closed by Sam.")).toBeVisible();
  await expect(page.locator(".log-text").getByText("ls -ln prices.txt")).toBeVisible();
  await say(page, "Who opened it, and what was typed and shown, stays on record.");
  await page.screenshot({ path: "../evidence-out/terminal-closed.png", fullPage: true });
  await stranger.dispose();
  program.close();
});

test("somebody works on a branch in a workbench, and goes on with it later", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  const repo = await Repository.create(owner, "bakery");
  const machine = await Machine.attach(request, owner, "workbench", `repo:${repo.id}`);
  repo.push("Say what the bakery needs", { "requirements.txt": "flask\n", "prices.txt": "bread 3\n" });
  const prompt = "\u001b[32m/work\u001b[0m # ";
  const files = new Map([["git status --short", ""], ["cat prices.txt", "bread 3\r\n"]]);
  const answer = (c: string) => {
    if (c.startsWith("echo rolls")) files.set("git status --short", " M prices.txt\r\n").set("cat prices.txt", "bread 3\r\nrolls 1\r\n");
    return (files.get(c) ?? "") + prompt;
  };
  const kept = "What you do not push is kept when this stops, but not files that Git ignores.\r\n";

  await signIn(page);
  await open(page, "code/bakery");
  await say(page, "Sam wants to change something, and has nothing installed for it.");
  await page.getByRole("button", { name: "Open workbench" }).click();
  await expect(page.getByRole("heading", { name: "Workbench on main" })).toBeVisible();
  await say(page, "A machine gets the branch and what the repository needs.");
  const work = await machine.take();
  await machine.terminal(work, `Getting ready.\r\nSuccessfully installed flask-3.1.0\r\n${kept}${prompt}`, answer);
  const screen = page.getByRole("textbox", { name: "Terminal of main" });
  await expect(page.getByText("Successfully installed flask").first()).toBeVisible();
  const type = async (line: string) => {
    await screen.pressSequentially(line, { delay: 40 });
    await screen.press("Enter");
  };
  await say(page, "It is ready to work in, in the browser.");
  await type("echo rolls 1 >> prices.txt");
  await type("git status --short");
  await expect(page.getByText("M prices.txt").first()).toBeVisible();
  await page.screenshot({ path: "../evidence-out/workbench.png", fullPage: true });
  await look(page);
  const editor = page.getByRole("link", { name: "Open in VS Code" });
  await editor.scrollIntoViewIfNeeded();
  expect(await editor.getAttribute("href")).toMatch(/^vscode:\/\/vscode-remote\/ssh-remote\+[a-z0-9]+\.workbench\/work$/);
  await say(page, "Sam's own editor can work here too, over SSH.");
  await look(page);

  await say(page, "Nothing is pushed yet. Sam closes it anyway.");
  await machine.unpushed(work, "a bundle");
  await page.getByRole("button", { name: "Close workbench" }).click();
  await expect(page.getByText("It is stopping.")).toBeVisible();
  expect(await machine.renew(work)).toBe(true);
  await machine.finish(work, true);
  await expect(page.getByText("Closed by Sam.")).toBeVisible();
  await expect(page.getByText("What was not pushed is kept until")).toBeVisible();
  await say(page, "The machine is given back, and what was not pushed is kept for 14 days.");
  await page.screenshot({ path: "../evidence-out/workbench-closed.png", fullPage: true });

  await open(page, "workflows/workbenches");
  await say(page, "All workbenches are in one list.");
  await look(page);

  await owner.use("secrets_set", { place: `repo:${repo.id}`, name: "FLOUR_KEY", value: "what the mill asks for" });
  await open(page, `workflows/secrets?in=repo:${repo.id}`);
  await say(page, "Workbenches have no secrets. Whoever manages one can allow it for one person.");
  await page.getByRole("button", { name: "Allow in workbenches" }).click();
  const allow = page.getByRole("dialog");
  await allow.getByRole("combobox", { name: "Person" }).fill("Sam");
  await page.getByRole("option", { name: "Sam" }).first().click();
  await allow.getByRole("button", { name: "Allow" }).click();
  await expect(allow.getByText("can read its value and keep it")).toBeVisible();
  await allow.getByRole("checkbox", { name: "able to read the value" }).check();
  await say(page, "That person can then read the value, and this has to be said.");
  await page.screenshot({ path: "../evidence-out/workbench-secret-allow.png" });
  await allow.getByRole("button", { name: "Allow" }).click();
  await expect(page.getByText("can read it in their workbenches in bakery")).toBeVisible();
  await page.screenshot({ path: "../evidence-out/workbench-secret.png", fullPage: true });
  await look(page);

  await open(page, "workflows/workbenches");
  await page.getByRole("link", { name: "main" }).first().click();
  await page.getByRole("button", { name: "Open it again" }).click();
  await expect(page.getByText("FLOUR_KEY")).toBeVisible();
  const more = await machine.take(work);
  await machine.terminal(more, `Getting ready.\r\n${kept}${prompt}`, answer);
  await expect(screen).toBeVisible();
  await expect(page.getByText("Getting ready.").first()).toBeVisible();
  await type("cat prices.txt");
  await expect(page.getByText("rolls 1").first()).toBeVisible();
  await say(page, "Opened again, it goes on where Sam stopped.");
  await look(page);
});

test("someone who can only read opens a workbench where policy says so", async ({ page, request }) => {
  const owner = Agent.owner(request);
  const repo = await Repository.create(owner, "windmill");
  const place = `repo:${repo.id}`;
  const machine = await Machine.attach(request, owner, "windmill", place);
  repo.push("Say what the windmill needs", { "requirements.txt": "flask\n" });
  // Whoever can change the code opens the first, which says what they are like.
  await asSam(request, "workbenches_open", { repo: repo.id });
  const first = await machine.take();
  await machine.finish(first, true);
  await joinAs(page, request, "Tilda");
  await open(page, "code/windmill");
  await expect(page.getByText("requirements.txt").first()).toBeVisible();
  await expect(page.getByRole("button", { name: "Open workbench" })).toHaveCount(0);

  await asSam(request, "policy_set", { place, allows: { readers_open_workbenches: true }, reason: "To try things" });
  await page.reload();
  await page.getByRole("button", { name: "Open workbench" }).click();
  await expect(page.getByRole("heading", { name: "Workbench on main" })).toBeVisible();
  const work = await machine.take(first);
  await machine.terminal(work, "# ", () => "# ");
  await expect(page.getByText("nothing can be pushed from here")).toBeVisible();
  await page.screenshot({ path: "../evidence-out/workbench-reader.png", fullPage: true });
});

const greeter = `name = "Answer new tickets"
about = "Looks into a ticket and opens a follow-up"
may = { write = ["team:service"], reach = ["status.example.com"] }

[[on]]
event = "ticket.created"
when = "event.subject matches 'ticket:*'"

[[steps]]
id = "look"
name = "Look for the cause"
run = "./look.sh"
env = { TICKET = "{{ event.subject }}" }

[[steps]]
id = "tell"
name = "Tell the status page"
call = { method = "POST", url = "https://status.example.com/news", body = { about = "{{ event.subject }}", cause = "{{ steps.look.output.cause }}" } }

[[steps]]
id = "follow"
name = "Open a follow-up"
act = { op = "tickets.create", input = { team = "service", title = "Follow up {{ event.subject }}" } }
`;

test("a workflow is tested with something that happened, before it does anything", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { name: "Service", handle: "service" });
  await owner.use("tickets_create", { team: "service", title: "The shop is slow at noon" });
  const count = async () => (await owner.use("tickets_list", { team: "service", limit: 200 })).items.length;
  const before = await count();
  const w = await owner.use("workflows_save", { place: "team:service", text: greeter });
  await signIn(page);
  await say(page, "Sam wrote a workflow that acts on new tickets, and wants to see what it does first.");
  await open(page, `workflows/w/${w.id}/text`);
  await asText(page);
  const text = page.getByRole("textbox", { name: "The workflow as text" });
  await rewrite(text, greeter.replace("Follow up", "Look again at"));
  await expect(page.getByText("No mistakes found")).toBeVisible();
  await page.getByRole("link", { name: "Test this" }).click();
  await expect(page.getByText("This tests your text, which is not saved.")).toBeVisible();
  await say(page, "A test takes something that really happened, or a made-up event.");
  await expect(page.getByRole("radio").first()).toBeChecked();
  await look(page);
  await page.getByRole("button", { name: "Test workflow" }).click();
  await expect(page.getByText("This was a test. Nothing outside of it changed.")).toBeVisible();
  const steps = page.getByRole("region", { name: "Steps" }).or(page.locator(".workflows-steps").first()).first();
  await expect(steps.getByText("Not done").first()).toBeVisible();
  await say(page, "Each step shows what it would do, with the values of that ticket filled in.");
  await expect(page.getByText("Look again at ticket:").first()).toBeVisible();
  await expect(page.getByText("{{ steps.look.output.cause }}").first()).toBeVisible();
  await look(page);
  await page.screenshot({ path: "../evidence-out/workflow-test.png", fullPage: true });
  expect(await count()).toBe(before);

  await say(page, "The first step is slow, so Sam writes its result, to see the rest.");
  await page.getByRole("link", { name: "Test again" }).click();
  await page.getByLabel("Look for the cause").selectOption({ label: "Uses a result that I write" });
  await page.getByLabel("Its output, as JSON").fill('{ "cause": "The cache is too small" }');
  await say(page, "The last step may really act this time.");
  await page.getByLabel("Open a follow-up").selectOption({ label: "Really does it" });
  await page.getByRole("button", { name: "Test workflow" }).click();
  await expect(page.getByText("Only the steps that were allowed to act")).toBeVisible();
  await expect(page.getByText("The cache is too small").first()).toBeVisible();
  await expect.poll(count).toBe(before + 1);
  await say(page, "One ticket was made, by the step that Sam let act. The status page heard nothing.");
});

test("whoever has a file finds out what made it, and a changed file is not known", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { handle: "origins", name: "Origins" });
  const machine = await Machine.attach(request, owner, "signer", "team:origins");
  const text = `name = "Build the app"\non = [{ by_hand = true }]\n[[steps]]\nid = "build"\nname = "Build"\nrun = "make app"\nkeep = [{ path = "app.js" }]\n`;
  const w = await owner.use("workflows_save", { place: "team:origins", text });
  await owner.use("workflows_turn_on", { workflow: w.id });
  const run = await owner.use("workflows_start", { workflow: w.id });
  const build = await machine.take();
  await machine.keep(build, "app.js", "console.log('the shop')\n");
  await machine.finish(build, true, { images: [{ name: "docker.io/library/node:22", digest: `sha256:${"c0ffee12".repeat(8)}` }] });
  await signIn(page);
  await open(page, `workflows/run/${run.id}`);
  await say(page, "This run built a file. Every file it keeps carries a signed statement of what made it.");
  await page.getByRole("link", { name: "Where it came from" }).first().click();
  await expect(page.getByText("The signature fits this statement")).toBeVisible();
  await expect(page.getByText("docker.io/library/node:22")).toBeVisible();
  await expect(page.getByText("BEGIN PUBLIC KEY")).toBeVisible();
  await look(page);
  await page.screenshot({ path: "../evidence-out/origin.png", fullPage: true });
  await say(page, "Later someone only has the file. Choosing it finds the same statement.");
  await open(page, "workflows/origin");
  const choose = async (body: string) => page.getByLabel("Choose a file").setInputFiles({ name: "app.js", mimeType: "text/javascript", buffer: Buffer.from(body) });
  await choose("console.log('the shop')\n");
  await expect(page.getByText("The signature fits this statement")).toBeVisible();
  await say(page, "With one character changed, it is a file that nothing here made.");
  await choose("console.log('the shoq')\n");
  await expect(page.getByText("No step here made this file")).toBeVisible();
});

test("a repository without checks is offered some that fit it, and one action turns them on", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  const repo = await Repository.create(owner, "pretzel-stand");
  const machine = await Machine.attach(request, owner, "tester", `repo:${repo.id}`);
  repo.push("Start", {
    "shop/package.json": JSON.stringify({ name: "pretzel-stand", scripts: { build: "vite build", test: "node --test" }, engines: { node: ">=24" } }),
    "shop/package-lock.json": "{}",
    "shop/bake.test.js": "",
    "api/go.mod": "module pretzel-stand\n\ngo 1.24\n",
    "tools/package.json": JSON.stringify({ name: "tools" }),
  });
  await signIn(page);
  await open(page, `workflows/all?in=repo:${repo.id}`);
  await say(page, "This repository is new and has no checks. Plumbline read its files, and proposes how to test it.");
  await expect(page.getByText("npm run test")).toBeVisible();
  await expect(page.getByText("go vet ./...")).toBeVisible();
  await expect(page.getByText("tools/package.json")).toBeVisible();
  await look(page);
  await page.screenshot({ path: "../evidence-out/quick.png", fullPage: true });
  await say(page, "One click accepts it, and the first run starts at once for the newest version.");
  await page.getByRole("button", { name: "Turn on these checks" }).click();
  await expect(page.getByRole("heading", { name: "Checks" })).toBeVisible();
  const first = await machine.take();
  const second = await machine.take(first);
  await machine.say(first, "4 tests\nall passed\n");
  await machine.finish(first, true);
  await machine.finish(second, true);
  await expect(page.locator(".facts").getByText("Succeeded")).toBeVisible();
  await say(page, "Both parts pass. From now on every push is tested the same way.");
  repo.push("Bake longer", { "bake.js": "// 40 minutes\n" });
  await machine.finish(await machine.take(), true);
  await machine.finish(await machine.take(), true);
  await open(page, `workflows/runs?in=repo:${repo.id}`);
  await expect(page.locator(".rows li")).toHaveCount(2);
});

test("a step that keeps failing is one problem, until it succeeds", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  // A team of its own, so that the machine gets no work of other scripts.
  await owner.use("access_create_team", { name: "Nightly", handle: "nightly" });
  const machine = await Machine.attach(request, owner, "nightly", "team:nightly");
  const text = `name = "Nightly backup"\non = [{ by_hand = true }]\n[[steps]]\nid = "copy"\nrun = "./backup"\n`;
  const w = await owner.use("workflows_save", { place: "team:nightly", text, on: true });
  const once = async (ok: boolean) => {
    await owner.use("workflows_start", { workflow: w.id });
    await machine.finish(await machine.take(), ok, ok ? {} : { note: "The command ended with 1.", by_command: true });
  };
  await once(true);
  for (let i = 0; i < 3; i++) await once(false);
  await signIn(page);
  await open(page, `workflows/w/${w.id}`);
  await expect(page.getByLabel("What fails now").getByText("in 3 runs")).toBeVisible();
  // Next to the facts about the workflow the list is narrow. Each line still ends where the list ends.
  const past = await page.locator(".row").evaluateAll((rows) => rows.map((r) => (r.querySelector("time")?.getBoundingClientRect().right ?? 0) - r.getBoundingClientRect().right));
  expect(past).toHaveLength(4);
  expect(Math.max(...past)).toBeLessThanOrEqual(0);
  await say(page, "The backup failed three nights in a row. That is one problem, told once, with its first and latest run.");
  await look(page);
  await page.screenshot({ path: "../evidence-out/problem.png", fullPage: true });
  await once(true);
  await expect(page.getByLabel("What fails now")).toBeHidden();
  await say(page, "Once the step succeeds, the problem is over by itself. If it fails again, that is news again.");
});

test("what another service reports about a version is shown next to our own checks, as reported", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  const repo = await Repository.create(owner, "cider");
  const machine = await Machine.attach(request, owner, "picker", `repo:${repo.id}`);
  const text = `name = "Orchard"\non = [{ event = "branch.moved" }]\n[[steps]]\nid = "test"\nrun = "make test"\ncheck = "tests"\n`;
  await owner.use("workflows_save", { place: `repo:${repo.id}`, text, on: true });
  const commit = repo.push("Start", { a: "a\n" });
  const step = await machine.take();
  await machine.finish(step, true);
  await signIn(page);
  await open(page, `workflows/run/${step.run}`);
  await say(page, "This run is a check on one exact version. The commit leads to all checks on it.");
  await page.getByTitle("All checks on this version").click();
  await expect(page.getByRole("link", { name: /tests/ })).toBeVisible();
  await say(page, "Now a license scanner somewhere else reports how its own check goes.");
  const report = { repo: repo.id, commit, name: "licenses", link: "https://scanner.example/7" };
  await owner.use("checks_report", { ...report, state: "running" });
  await expect(page.getByText("Running")).toBeVisible();
  await owner.use("checks_report", { ...report, state: "failed" });
  await expect(page.getByText("Failed")).toBeVisible();
  await expect(page.getByText("Reported", { exact: true })).toBeVisible();
  await look(page);
  await page.screenshot({ path: "../evidence-out/checks.png", fullPage: true });
  await say(page, "It appears at once, and always says that it was reported, and by whom.");
});

test("a shared step is found in the catalog, used, and never changes by itself", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  const shared = (say: string) => `name = "Notify the harbor"
about = "Tells the harbor office about a ship"
help = "Name the ship. The office answers within the hour."
on = [{ called = true }]
inputs = [{ name = "ship", about = "The name of the ship" }]

[[steps]]
id = "tell"
env = { SHIP = "{{ inputs.ship }}" }
run = "${say} $SHIP"
`;
  const harbor = await owner.use("workflows_save", { place: "org", text: shared("./tell"), on: true });
  await signIn(page);
  await open(page, "workflows/components");
  await say(page, "Some steps are needed again and again. The catalog has those that come with Plumbline, and those that colleagues share.");
  await expect(page.getByRole("link", { name: "Find secrets" })).toBeVisible();
  await look(page);
  await page.screenshot({ path: "../evidence-out/components.png", fullPage: true });
  await page.getByRole("searchbox", { name: "Find a component" }).fill("harbor");
  await page.getByRole("link", { name: "Notify the harbor" }).click();
  await say(page, "Its page says what it asks for, how to use it, and everything it does.");
  await expect(page.getByText("Has to be given")).toBeVisible();
  await look(page);
  await page.screenshot({ path: "../evidence-out/component.png", fullPage: true });
  await page.getByRole("link", { name: "Use in a new workflow" }).click();
  await asText(page);
  const text = page.getByRole("textbox", { name: "The workflow as text" });
  await expect(text).toContainText(`uses = "${harbor.id}@1"`);
  await expect(page.getByText("No mistakes found")).toBeVisible();
  await say(page, "One click starts a workflow with it.");
  await page.getByRole("button", { name: "Save workflow" }).click();
  await expect(page.getByRole("link", { name: "Runs", exact: true })).toBeVisible();

  await owner.use("workflows_save", { workflow: harbor.id, text: shared("./shout") });
  await page.getByRole("link", { name: "Runs", exact: true }).click();
  await expect(page.getByText("A component it uses has a newer version")).toBeVisible();
  await look(page);
  await page.screenshot({ path: "../evidence-out/newer-component.png", fullPage: true });
  await say(page, "When the step is changed, this workflow stays as it is, and says that there is something newer.");
});

test("a failed run is handed to an agent, and a paused one says what it holds up", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  // A team of its own, so that the machine gets no work of other scripts.
  await owner.use("access_create_team", { name: "Press", handle: "press" });
  const machine = await Machine.attach(request, owner, "press", "team:press");
  const text = `name = "Print the paper"\non = [{ by_hand = true }]\n[[steps]]\nid = "press"\nrun = "./press"\n`;
  const w = await owner.use("workflows_save", { place: "team:press", text, on: true });
  const failed = await owner.use("workflows_start", { workflow: w.id });
  await machine.finish(await machine.take(), false, { note: "The command ended with 1.", by_command: true });
  await owner.use("agents_save", { text: `name = "Mender"\nabout = "Repairs what breaks"\ninstructions = "Find the cause first."\n` });
  await signIn(page);
  await open(page, `workflows/run/${failed.id}`);
  await say(page, "The press failed. Nobody has set up an agent for this yet, so Plumbline offers to.");
  await page.getByRole("link", { name: "Let an agent fix failures like this" }).click();
  await asText(page);
  // It offers the first agent there is, which is another one if other scripts ran before.
  const offered = (await owner.use("agents_list", {})).items.find((a: { outside: boolean; paused: boolean }) => !a.outside && !a.paused);
  await expect(page.getByRole("textbox", { name: "The workflow as text" })).toContainText(offered?.member.id ?? "no agent");
  await expect(page.getByText("No mistakes found")).toBeVisible();
  await look(page);
  await page.getByRole("button", { name: "Save workflow" }).click();
  await page.getByRole("button", { name: "Turn on" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Turn on" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await open(page, `workflows/run/${failed.id}`);
  await expect(page.getByRole("button", { name: "Ask an agent: Fix what failed" })).toBeVisible();
  await say(page, "From now on, one click hands a failure to the agent.");
  await page.screenshot({ path: "../evidence-out/ask-an-agent.png", fullPage: true });
  await page.getByRole("button", { name: "Ask an agent: Fix what failed" }).click();
  await expect(page.getByRole("heading", { name: "Fix what failed" })).toBeVisible();

  // An agent changes it, so stopping all agents reaches its runs too.
  const typist = await Agent.join(request, "Typist", "press");
  await owner.use("access_give", { place: "team:press", to: { member: typist.id }, level: "manage" });
  await typist.use("workflows_save", { workflow: w.id, text: text.replace("./press", "./press --quiet") });
  const first = await owner.use("workflows_start", { workflow: w.id });
  const second = await owner.use("workflows_start", { workflow: w.id });
  await owner.use("runs_pause", { run: first.id });
  await open(page, `workflows/run/${second.id}`);
  await expect(page.getByText("an earlier run is paused")).toBeVisible();
  await say(page, "This run waits for one that somebody paused. It says so, and leads there.");
  await look(page);
  await page.screenshot({ path: "../evidence-out/held-up.png", fullPage: true });
  await page.getByRole("link", { name: "Open that run" }).click();
  await expect(page.getByText("Paused by hand")).toBeVisible();
  await owner.use("agents_stop_all", { place: "team:press" });
  const why = page.getByRole("status").filter({ hasText: "Paused for more than one reason" });
  await expect(why.getByRole("listitem")).toHaveText([/Paused by hand/, /Paused by an emergency stop/]);
  await say(page, "Then all agents are stopped. The run keeps both reasons, and goes on when neither is left.");
  await look(page);
  await page.screenshot({ path: "../evidence-out/paused-twice.png", fullPage: true });
  await page.getByRole("button", { name: "Resume run" }).click();
  await expect(why).toHaveCount(0);
  await expect(page.getByText("Paused by an emergency stop")).toBeVisible();
  await owner.use("agents_lift_stop", { place: "team:press", resume: true });
  await expect(page.getByText("Paused by an emergency stop")).toHaveCount(0);
});

test("a change to a workflow waits for a second person", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  const text = (say: string) => `name = "Pay the invoices"\non = [{ by_hand = true }]\n[[steps]]\nid = "pay"\nrun = "./pay ${say}"\n`;
  const w = await owner.use("workflows_save", { place: "org", text: text("--limit 100"), on: true });
  await signIn(page);
  await open(page, `workflows/w/${w.id}`);
  await say(page, "This workflow pays invoices, so no one should change it alone.");
  await page.getByRole("button", { name: "Ask for a second person" }).click();
  await expect(page.getByText("Need a second person")).toBeVisible();
  await page.getByRole("link", { name: "Steps", exact: true }).click();
  await asText(page);
  await expect(page.getByText("No mistakes found")).toBeVisible();
  await rewrite(page.getByRole("textbox", { name: "The workflow as text" }), text("--limit 9000"));
  await page.getByRole("button", { name: "Save workflow" }).click();
  await expect(page.getByText("Version 2 waits to be accepted")).toBeVisible();
  await expect(page.getByRole("button", { name: "Accept workflow" })).toHaveCount(0);
  await say(page, "The change is saved, and does nothing yet. Whoever made it cannot accept it.");
  await look(page);
  await page.screenshot({ path: "../evidence-out/second-person.png", fullPage: true });
  await page.getByRole("link", { name: "See what changed" }).click();
  await expect(page.getByRole("list", { name: "What changed" })).toContainText("./pay --limit 9000");
  await look(page);
  await page.getByRole("button", { name: "Decline change" }).click();
  await expect(page.getByText("Version 2 waits to be accepted")).toHaveCount(0);
  await say(page, "Sam sees the mistake and declines it. The version before stays in force.");
});

test("a person sees what an agent had a part in, and accepts it", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { name: "Harbour", handle: "harbour" });
  await owner.use("access_create_team", { name: "Customs", handle: "customs" });
  const pilot = await Agent.join(request, "Pilot", "harbour");
  await owner.use("access_give", { place: "team:harbour", to: { member: pilot.id }, level: "manage" });
  const ticket = (team: string) => `[[steps]]\nid = "${team}"\nact = { op = "tickets.create", input = { team = "${team}", title = "A ship is here" } }\n`;
  const text = (teams: string[]) => `name = "Greet ships"\non = [{ by_hand = true }]\nmay = { write = [${teams.map((x) => `"team:${x}"`).join(", ")}] }\n${teams.map(ticket).join("")}`;
  const w = await pilot.use("workflows_save", { place: "team:harbour", text: text(["harbour"]), on: true });
  await owner.use("workflows_save", { workflow: w.id, text: text(["harbour", "customs"]) });
  await signIn(page);
  await open(page, `workflows/w/${w.id}`);
  const made = page.getByRole("status").filter({ hasText: "Agents had a part in this" });
  await expect(made.getByText("Pilot")).toBeVisible();
  await expect(made.getByText("Change things in Customs")).toBeVisible();
  await say(page, "An agent added this workflow. So it can do no more than that agent, whatever its text says.");
  await look(page);
  await page.screenshot({ path: "../evidence-out/made-by-an-agent.png", fullPage: true });
  await made.getByRole("button", { name: "Accept as it stands" }).click();
  const all = page.getByRole("dialog");
  await expect(all.getByText("Change things in Customs")).toBeVisible();
  await say(page, "Sam reads what it does, and what it may do from now on, and accepts it.");
  await look(page);
  await all.getByRole("button", { name: "Accept workflow" }).click();
  await expect(made).toHaveCount(0);

  // The agent may change it no longer by itself.
  const change = await pilot.use("workflows_save", { workflow: w.id, text: text(["harbour", "customs"]).replace("is here", "has come") });
  expect(change.version).toBe(2);
  const waits = page.getByRole("status").filter({ hasText: "Version 3 waits to be accepted" });
  await expect(waits.getByText("Whoever changed it may not do this themselves")).toBeVisible();
  await say(page, "It can do more than the agent now. What the agent changes waits for a person.");
  await look(page);
  await page.screenshot({ path: "../evidence-out/agent-change-waits.png", fullPage: true });
  await waits.getByRole("button", { name: "Accept workflow" }).click();
  await expect(waits).toHaveCount(0);
});

test("what is written is completed with what exists, and an earlier version is compared and restored", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  const secret = { place: "org", name: "BAKERY_KEY", value: "flour-and-water" };
  await owner.use("secrets_set", secret);
  const ovens = await owner.use("chat_create_channel", { name: "ovens", purpose: "What is baking" });
  const text = (when: string) => `name = "Bake at night"\non = [{ schedule = "${when}", zone = "Etc/UTC" }]\n[[steps]]\nid = "bake"\nrun = "./bake"\n`;
  const w = await owner.use("workflows_save", { place: "org", text: text("0 3 * * *"), on: true });
  await owner.use("workflows_save", { workflow: w.id, text: text("0 5 * * *") });
  await signIn(page);
  await open(page, `workflows/w/${w.id}/text`);
  await asText(page);
  const box = page.getByRole("textbox", { name: "The workflow as text" });
  await say(page, "The baker needs a key. The text offers the secrets that exist here.");
  await box.click();
  await page.keyboard.press("ControlOrMeta+End");
  await page.keyboard.type('secrets = ["BAK');
  await page.getByRole("option", { name: /BAKERY_KEY/ }).click();
  await expect(box).toContainText('"BAKERY_KEY"');
  await expect(page.getByText("Add BAKERY_KEY to may.secrets")).toBeVisible();
  await say(page, "It also says at once what is still missing.");
  await look(page);
  await page.screenshot({ path: "../evidence-out/suggestions.png", fullPage: true });
  await page.keyboard.press("ControlOrMeta+End");
  await page.keyboard.insertText('\n[[steps]]\nid = "tell"\nact = { op = "chat.post", input = { conversation = ');
  await page.keyboard.type('"');
  await page.getByRole("option", { name: /#ovens/ }).click();
  await expect(box).toContainText(`"channel:${ovens.id}`);
  await page.getByRole("button", { name: "Undo all changes" }).click();
  await page.getByRole("link", { name: "Versions", exact: true }).click();
  await expect(page.getByText("What version 2 changed")).toBeVisible();
  await say(page, "Every version is kept. The second one moved baking to five.");
  await look(page);
  await page.screenshot({ path: "../evidence-out/versions.png", fullPage: true });
  await page.getByRole("button", { name: /^Version 1/ }).click();
  await page.getByRole("button", { name: "Restore this version" }).click();
  await expect(page.getByText("Version 1 is in force again, as version 3")).toBeVisible();
  await say(page, "One click brings the first back, as a new version, so nothing is lost.");
});

test("a workflow is changed as a drawing, and its text keeps its comments", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  const text = `# Agreed with the harbor master.\nname = "Open the lock"\non = [{ by_hand = true }]\n\n[[steps]]\nid = "check"\nname = "Check the water"\nrun = "./check" # Takes a minute.\n\n[[steps]]\nid = "open"\nname = "Open the gate"\nrun = "./open"\n`;
  const w = await owner.use("workflows_save", { place: "org", text });
  await signIn(page);
  await open(page, `workflows/w/${w.id}/text`);
  await say(page, "This workflow opens a lock. Nobody is asked before the gate moves.");
  await page.getByRole("button", { name: "Add a step after Check the water" }).click();
  await page.getByRole("menuitem", { name: /^Question/ }).click();
  // The step stays open while what is wrong with it is found, however slowly someone types.
  await expect(page.locator(".write-bar").getByText("1 mistake")).toBeVisible();
  await page.getByRole("textbox", { name: "Name" }).fill("Ask the master");
  await page.getByRole("textbox", { name: "Question", exact: true }).fill("Is the lock clear?");
  await expect(page.getByText("No mistakes found")).toBeVisible();
  await say(page, "Sam adds a question between the two steps. What it can do and what is wrong is worked out all the time.");
  await look(page);
  await page.screenshot({ path: "../evidence-out/workflow-drawing.png", fullPage: true });
  await page.emulateMedia({ colorScheme: "dark" });
  await page.setViewportSize({ width: 390, height: 844 });
  await look(page);
  await page.evaluate(() => Promise.all(document.getAnimations().map((x) => x.finished.catch(() => undefined))));
  await page.screenshot({ path: "../evidence-out/workflow-drawing-phone.png", fullPage: true });
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.emulateMedia({ colorScheme: "light" });
  await asText(page);
  const box = page.getByRole("textbox", { name: "The workflow as text" });
  await expect(box).toContainText('question = "Is the lock clear?"');
  await expect(box).toContainText("# Agreed with the harbor master.");
  await expect(box).toContainText("# Takes a minute.");
  await say(page, "The text says the same, with its comments where they were.");
  await rewrite(box, (await owner.use("workflows_get", { workflow: w.id })).version.text.replace("Open the gate", "Open both gates"));
  await page.getByRole("button", { name: "Drawing", exact: true }).click();
  await expect(page.getByRole("button", { name: /^Open both gates/ })).toBeVisible();
  await expect(page.getByRole("button", { name: /^Ask the master/ })).toHaveCount(0);
  await say(page, "It goes the other way as well.");
  // The new version is known here before the answer to saving it, and it is nobody else's.
  let warned = -1;
  await page.route("**/workflows.save", async (route) => {
    const response = await route.fetch();
    await page.waitForTimeout(1000);
    warned = await page.getByText("Someone else saved another version").count();
    await route.fulfill({ response });
  });
  await page.getByRole("button", { name: "Save workflow" }).click();
  await expect(page.getByText("Saved as version 2")).toBeVisible();
  expect(warned).toBe(0);
  expect((await owner.use("workflows_get", { workflow: w.id })).version.text).toContain("Open both gates");
});

test("each event shows the run it started or why it did not, and missed ones can be started", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  const team = await owner.use("access_create_team", { name: "Harbor", handle: "harbor" });
  const text = `name = "Greet each urgent ticket"\non = [{ event = "ticket.created", when = "event.about.type == 'bug'" }]\n[[steps]]\nid = "greet"\nrun = "./greet"\n`;
  const w = await owner.use("workflows_save", { place: team.scope, text, on: true });
  const ticket = (title: string, kind: string) => owner.use("tickets_create", { team: team.scope.slice("team:".length), title, type: kind });
  await ticket("The crane is stuck", "bug");
  await ticket("Paint the crane", "task");
  await signIn(page);
  await open(page, `workflows/w/${w.id}/events`);
  await expect(page.getByText("A condition did not hold")).toBeVisible();
  await say(page, "Two tickets, one run. For the other, it says which condition did not hold, and what was there instead.");
  await look(page);
  await page.screenshot({ path: "../evidence-out/considered.png", fullPage: true });
  await page.getByRole("button", { name: "Pause workflow" }).click();
  await expect(page.getByRole("button", { name: "Turn on" })).toBeVisible();
  await ticket("The gate is open", "bug");
  await expect(page.getByRole("button", { name: "Missed while paused, 1" })).toBeVisible();
  await page.getByRole("button", { name: "Turn on" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Turn on" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await page.getByRole("button", { name: "Missed while paused, 1" }).click();
  await say(page, "What happened while it was paused is kept, and starts only if someone wants it to.");
  await page.getByRole("button", { name: "Start it now" }).click();
  await expect(page.getByRole("heading", { name: "Steps" })).toBeVisible();
});

test("a test that cannot be relied on is found, looked into, and set aside for a while", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  const repo = await Repository.create(owner, "clock");
  const place = `repo:${repo.id}`;
  const machine = await Machine.attach(request, owner, "tester", place);
  const text = `name = "Test the clock"\non = [{ by_hand = true }]\n[[steps]]\nid = "test"\nrun = "make test"\nkeep = [{ path = "results/*.xml", format = "junit" }]\n`;
  const w = await owner.use("workflows_save", { place, text, on: true });
  const main = repo.push("Start", { a: "a\n" });
  const once = async (failing: string[], commit?: string) => {
    const run = await owner.use("workflows_start", { workflow: w.id, ...(commit ? { contents: { repo: repo.id, commit } } : {}) });
    const step = await machine.take();
    await machine.keep(step, "results/clock.xml", cases(failing));
    await machine.finish(step, failing.length === 0, failing.length ? { note: "The command ended with 1.", by_command: true } : {});
    return run.id;
  };
  await once([]);
  const failed = await once(["sends a receipt"]);
  await signIn(page);
  await open(page, `workflows/run/${failed}`);
  await expect(page.locator(".test").first()).toContainText("sends a receipt");
  await expect(page.locator(".test").first()).toContainText("Unreliable");
  await say(page, "The same code passed a moment ago, so this test is marked as unreliable. Failures come first.");
  await page.getByRole("button", { name: "Slowest first" }).click();
  await expect(page.locator(".test").first()).toContainText("empties the basket");
  await page.getByRole("button", { name: "Failures first" }).click();
  await page.locator(".test").first().getByRole("button", { name: "History" }).click();
  await expect(page.getByRole("dialog").getByText("It passed and failed on the same contents")).toBeVisible();
  await look(page);
  await page.screenshot({ path: "../evidence-out/test-history.png" });
  await page.keyboard.press("Escape");

  await once([]);
  repo.git("checkout", "-q", "-b", "faster");
  await once(["pays by card"], repo.push("Skip a check", { a: "b\n" }));
  const later = await once(["pays by card"], repo.push("Change nothing that matters", { b: "b\n" }));
  await open(page, `workflows/run/${later}`);
  await expect(page.locator(".test").first()).toContainText("pays by card");
  await expect(page.locator(".test").first()).toContainText("Passed before");
  await expect(page.getByText(`Compared with ${main.slice(0, 8)}`)).toBeVisible();
  await say(page, "On a branch, tests are compared with the main branch. This one was broken by the branch, two commits ago.");
  await look(page);
  await open(page, `workflows/tests?in=${encodeURIComponent(place)}`);
  await say(page, "It is on the list of unreliable tests, with someone who looks after it.");
  await page.getByRole("button", { name: "Set test aside" }).click();
  await page.getByRole("textbox", { name: "Reason" }).fill("Waits for a real clock.");
  await page.getByRole("dialog").getByRole("button", { name: "Set test aside" }).click();
  await expect(page.getByText("the check that has it counts as weakened")).toBeVisible();
  await say(page, "Setting it aside takes a reason and an end date, and shows as a weakened check.");
  await look(page);
  await page.screenshot({ path: "../evidence-out/unreliable.png", fullPage: true });
});

test("a run says what each step cost, what it kept, and what there is now because of it", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  // A team of its own, so that the machine gets no work of other scripts.
  await owner.use("access_create_team", { name: "Ovens", handle: "ovens" });
  const machine = await Machine.attach(request, owner, "oven", "team:ovens");
  const old = await owner.use("tickets_create", { team: "ovens", title: "Measure the oven" });
  const text = `name = "Measure the oven"
on = [{ by_hand = true }]
may = { write = ["team:ovens"] }

[[steps]]
id = "measure"
name = "Measure"
run = "./measure"
keep = [{ path = "heat.txt" }]

[[steps]]
id = "report"
name = "Open a ticket"
needs = ["measure"]
act = { op = "tickets.create", input = { team = "ovens", title = "The oven is too hot" } }

[[steps]]
id = "tell"
name = "Rename the old one"
needs = ["report"]
act = { op = "tickets.update", input = { ticket = "${old.id}", title = "Measure the oven again" } }
`;
  const w = await owner.use("workflows_save", { place: "team:ovens", text, on: true });
  const run = await owner.use("workflows_start", { workflow: w.id });
  await signIn(page);
  await open(page, `workflows/run/${run.id}`);
  const measure = await machine.take();
  await say(page, "Every run has a page like this one, whatever it does. This one measures an oven.");
  await machine.say(measure, "Measuring for a while\n");
  await expect(page.getByText("Measuring for a while")).toBeVisible();
  await machine.keep(measure, "heat.txt", "261 degrees\n");
  await page.waitForTimeout(1500);
  await machine.finish(measure, true, { output: { degrees: 261 } });

  const part = (title: string) => page.locator("section").filter({ has: page.getByRole("heading", { name: title, exact: true }) });
  await expect(page.locator(".facts").getByText("Succeeded")).toBeVisible();
  await expect(page.locator("#step-0-0").getByTitle("What it cost")).toHaveText(/\$/);
  await expect(part("Cost")).toContainText("of $5.00");
  await expect(part("Files").getByRole("link", { name: "heat.txt" })).toBeVisible();
  await expect(part("What it made").getByRole("link", { name: /The oven is too hot/ })).toBeVisible();
  await expect(part("What else it changed").getByRole("link", { name: /Measure the oven again/ })).toBeVisible();
  await say(page, "It says what each step cost, which files it kept, and what there is now because of it.");
  await page.locator("#step-0-0 .step-line").click();
  await expect(page.locator("#step-0-0 .output")).toContainText("261");
  await look(page);
  await page.screenshot({ path: "../evidence-out/run-made.png", fullPage: true });
  await part("What it made").getByRole("link").click();
  await expect(page.getByRole("heading", { name: "The oven is too hot" })).toBeVisible();
});

const publish = `name = "Publish the shop"
about = "Puts the shop on the web after each change of main"
on = [{ event = "branch.moved" }, { event = "pull.created" }]
may = { prove = ["sts.amazonaws.com"], reach = ["*.amazonaws.com"] }

[[steps]]
id = "publish"
name = "Publish"
run = "aws s3 sync dist s3://shop"
prove = { AWS_WEB_IDENTITY_TOKEN_FILE = "sts.amazonaws.com" }
env = { AWS_ROLE_ARN = "arn:aws:iam::123456789012:role/shop" }
`;
test("a workflow is let in to a cloud without a stored key", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  const repo = await Repository.create(owner, "storefront-web");
  const machine = await Machine.attach(request, owner, "builder-7", `repo:${repo.id}`);
  repo.push("A shop", { "README.md": "The shop" });
  const { id } = await owner.use("workflows_save", { place: `repo:${repo.id}`, text: publish });
  await signIn(page);
  await open(page, `workflows/w/${id}`);
  await say(page, "This workflow publishes the shop to AWS. Nobody gave it a key.");
  await expect(page.getByRole("heading", { name: "Signs in without a key" })).toBeVisible();
  await page.getByRole("button", { name: "Turn on" }).click();
  await expect(page.getByRole("dialog")).toContainText("Prove to sts.amazonaws.com which workflow it is");
  await say(page, "Whoever turns it on sees that it can prove to AWS which workflow it is.");
  await page.getByRole("dialog").getByRole("button", { name: "Turn on" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);

  await page.getByRole("button", { name: "Let it in there" }).click();
  const box = page.getByRole("dialog");
  await expect(box.getByText("aws iam create-open-id-connect-provider")).toBeVisible();
  await box.getByRole("button", { name: "Copy Once for each AWS account" }).click();
  await expect(page.getByText("Copied")).toBeVisible();
  await say(page, "What AWS has to know is ready to copy. It lets in this workflow, and only for changes of main.");
  const policy = box.locator("pre", { hasText: "2012-10-17" });
  await policy.scrollIntoViewIfNeeded();
  const subject = /repo:[^"]*:branch:\w+/.exec(await policy.innerText())?.[0];
  expect(subject).toBeTruthy();
  await look(page);
  await page.screenshot({ path: "../evidence-out/proofs.png" });
  await box.getByRole("combobox", { name: "Whom it should let in" }).selectOption({ label: "Runs for a pull request" });
  await expect(box.getByText("before anyone has looked at it")).toBeVisible();
  await say(page, "A pull request is another case. It never passes for main, so AWS does not let it in.");
  await expect(policy).not.toContainText(subject ?? "");
  await box.getByRole("button", { name: "Close" }).click();

  repo.push("New prices", { "README.md": "The shop, with new prices" });
  const work = await machine.take();
  const proof = (await machine.proofs(work)).AWS_WEB_IDENTITY_TOKEN_FILE ?? "";
  const says = JSON.parse(Buffer.from(proof.split(".")[1] ?? "", "base64url").toString());
  expect([says.sub, says.aud, says.branch, says.exp - says.iat]).toEqual([subject, "sts.amazonaws.com", "main", 600]);
  await machine.say(work, "upload: dist/index.html to s3://shop/index.html\n");
  await open(page, `workflows/run/${work.run}`);
  await expect(page.getByText("upload: dist/index.html")).toBeVisible();
  await say(page, "Someone changes main, and the workflow runs. It has a proof for AWS that ends after ten minutes.");
  await look(page);
  await machine.finish(work, true);
  await expect(page.getByText("Succeeded").first()).toBeVisible();
});
