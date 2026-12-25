import type { APIRequestContext } from "@playwright/test";
import { expect, look, say, test } from "./film";
import { Code, type Files, Machine } from "./machine";
import { asSam, Agent, open, signIn, goTo } from "./product";

/** A small shop. `check.sh` runs everything that adds up a price, for real. */
const shop: Files = {
  "price.sh": "total() { echo $(($1 + $2)); }\n",
  "pages/cart.sh": ". ./price.sh\n[ \"$(total 2 3)\" = 5 ]\n",
  "check.sh": "for page in pages/*.sh; do sh \"$page\" || { echo \"$page does not work\"; exit 1; }; done\n",
};
const workflow = `
name = "Test"
about = "Runs every page of the shop."
on = [{ event = "queue.testing" }]
[[steps]]
id = "test"
run = "sh check.sh"
check = "test"
`;

async function start(request: APIRequestContext, name: string, settings: object, files = shop, text = workflow) {
  const boss = Agent.owner(request);
  const me = (await boss.use("access_me", {})).id;
  const code = await Code.create(boss, name, files);
  const rule = { pattern: "main", queue: true, checks: ["test"], bypass: [{ member: me }] };
  await asSam(request, "code_set_rule", { repo: code.id, rule, reason: "Changes used to break each other." });
  await asSam(request, "queue_set", { repo: code.id, ...settings, reason: "It suits how we work." });
  const { id } = await boss.use("workflows_save", { place: `repo:${code.id}`, text });
  await asSam(request, "workflows_turn_on", { workflow: id });
  const machine = await Machine.attach(boss, code);
  const propose = async (branch: string, title: string, change: Files, from?: string, into = "main") => {
    const head = code.push(branch, change, title, from);
    const made = await boss.use("pulls_create", { unsure: {}, repo: code.id, branch, title, description: `${title}.`, into });
    return { id: made.pull.id as number, head, title };
  };
  return { boss, code, machine, propose, queue: `queue/${code.id}/line/main` };
}

test("a bad combination never lands, and only the one responsible leaves the queue", { tag: "@film" }, async ({ page, request }) => {
  const s = await start(request, "shop", { most: 3, least: 3, wait_minutes: 30, retries: 1 });
  const rename = await s.propose("rename", "Call it sum, not total", {
    "price.sh": "sum() { echo $(($1 + $2)); }\n",
    "pages/cart.sh": ". ./price.sh\n[ \"$(sum 2 3)\" = 5 ]\n",
  });
  const receipt = await s.propose("receipt", "Show the total on the receipt", { "pages/receipt.sh": ". ./price.sh\n[ \"$(total 4 5)\" = 9 ]\n" });
  const about = await s.propose("about", "Say what the shop sells", { "pages/about.sh": "echo Lamps\n" });
  // Each of them works by itself.
  for (const p of [rename, receipt, about]) expect(s.code.run(p.head, "sh check.sh").ok).toBe(true);

  await signIn(page);
  await say(page, "Three pull requests wait to merge. The checks of each pass by itself.");
  await goTo(page, "Merge queues");
  await page.getByRole("link", { name: "shop / main" }).click();
  await expect(page.getByText("Nobody is in line")).toBeVisible();
  await say(page, "One renames a function. Another uses it by its old name. Nobody has noticed.");
  await page.getByRole("button", { name: "Add to merge queue" }).click();
  await page.getByRole("combobox", { name: "Pull request" }).fill("Call it");
  await page.getByRole("option", { name: /Call it sum/ }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Add to merge queue" }).click();
  await expect(page.getByRole("heading", { name: rename.title })).toBeVisible();
  await say(page, "The first is in line. The queue waits for others to test it with.");
  await page.getByRole("link", { name: "shop / main" }).click();
  await say(page, "Someone else queues the other two over MCP.");
  await s.boss.use("queue_add", { pull: receipt.id, head: receipt.head });
  await s.boss.use("queue_add", { pull: about.id, head: about.head });
  await expect(page.getByRole("heading", { name: "Being tested together" })).toBeVisible();
  await say(page, "All three are tested as one, on top of main, exactly as they would land.");
  await page.screenshot({ path: "../evidence-out/queue-together.png" });

  expect(await s.machine.work()).toBe(false);
  await expect(page.getByText("Failed, being tried again")).toBeVisible();
  await say(page, "Together they fail. A failed check gets one more try, in case it is only unreliable.");
  expect(await s.machine.work()).toBe(false);
  await expect(page.getByRole("heading", { name: "Failed", exact: false }).first()).toBeVisible();
  await say(page, "It fails again. So the queue tests parts of the group to find out who is responsible.");
  await page.screenshot({ path: "../evidence-out/queue-split.png" });

  const inLine = async () => (await s.boss.use("queue_get", { repo: s.code.id })).entries.length;
  await s.machine.workUntil(async () => (await inLine()) === 0, () => look(page));
  await expect(page.getByText("Nobody is in line")).toBeVisible();
  const recent = page.getByRole("list", { name: "Just now" });
  await expect(recent.getByRole("listitem").filter({ hasText: receipt.title })).toContainText("Removed");
  await expect(recent.getByRole("listitem").filter({ hasText: rename.title })).toContainText("Merged");
  await expect(recent.getByRole("listitem").filter({ hasText: about.title })).toContainText("Merged");
  expect(s.code.read("main", "price.sh")).toContain("sum()");
  expect(() => s.code.read("main", "pages/receipt.sh")).toThrow();
  await say(page, "The two that go together merged. The third is out, and main never broke.");
  await page.screenshot({ path: "../evidence-out/queue-recent.png" });

  await page.getByRole("link", { name: receipt.title }).click();
  await expect(page.getByRole("heading", { name: "Why it left" })).toBeVisible();
  await s.machine.workUntil(async () => !(await s.boss.use("queue_entry", { pull: receipt.id })).entry.removal.asking);
  await expect(page.locator(".queue-why")).toContainText(`pull request ${rename.id}`);
  await say(page, "Its page says why: it passes by itself, and fails together with the one that renamed the function.");
  await page.screenshot({ path: "../evidence-out/queue-removed.png", fullPage: true });
  await page.getByRole("heading", { name: "Tests" }).scrollIntoViewIfNeeded();
  await say(page, "Every test it was in is kept, with what it was tested on and each try.");

  await say(page, "Its author now uses the new name and pushes.");
  const head = s.code.push("receipt", { "pages/receipt.sh": ". ./price.sh\n[ \"$(sum 4 5)\" = 9 ]\n" }, "Use sum", "origin/main");
  await asSam(request, "queue_set", { repo: s.code.id, least: 1, reason: "Only this one is left." });
  await expect.poll(async () => (await s.boss.use("pulls_get", { pull: receipt.id })).pull.head).toBe(head);
  await page.reload();
  await page.getByRole("button", { name: "Queue again" }).click();
  await expect.poll(inLine).toBe(1);
  expect(await s.machine.work()).toBe(true);
  await expect.poll(inLine).toBe(0);
  await open(page, s.queue);
  await expect(page.getByRole("list", { name: "Just now" }).getByRole("listitem").first()).toContainText("Merged");
  expect(s.code.read("main", "pages/receipt.sh")).toContain("sum");
  await say(page, "Queued again, tested on what is on main now, and merged.");
  s.code.remove();
});

test("an urgent fix goes ahead, and the queue can be paused and frozen for all to see", { tag: "@film" }, async ({ page, request }) => {
  const s = await start(request, "office", { most: 1, at_once: 1 });
  const all = [];
  for (const [branch, title] of [["one", "Tidy the lobby"], ["two", "Paint the door"], ["three", "Fix the lock"]] as const)
    all.push(await s.propose(branch, title, { [`pages/${branch}.sh`]: `echo ${branch}\n` }));
  for (const p of all) await s.boss.use("queue_add", { pull: p.id, head: p.head });

  await signIn(page);
  await open(page, s.queue);
  await expect(page.locator(".queue-line .row")).toHaveCount(3);
  await say(page, "Three are in line. The first is being tested, and each says why it is where it is.");
  await page.getByRole("link", { name: "Fix the lock" }).click();
  await say(page, "The last one turns out to be urgent. Before anything changes, the queue says what it costs the others.");
  await page.getByRole("button", { name: "Change queue priority" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("combobox", { name: "Priority" }).selectOption({ label: "Urgent fix: ahead of everything, whatever the limits" });
  await expect(dialog.getByText("It goes from place 3 to 1.")).toBeVisible();
  await expect(dialog.getByText("tested again")).toBeVisible();
  await dialog.getByRole("textbox", { name: "Reason" }).fill("The front door does not close");
  await page.screenshot({ path: "../evidence-out/queue-priority.png" });
  await dialog.getByRole("button", { name: "Change queue priority" }).click();
  await expect(page.getByText("Place 1", { exact: true })).toBeVisible();
  await expect(page.getByText("The front door does not close")).toBeVisible();
  await say(page, "It is first now. Who did it and why is part of its history.");

  await page.getByRole("link", { name: "office / main" }).click();
  await expect(page.locator(".queue-line .row").first()).toContainText("Fix the lock");
  await expect(page.locator(".queue-line .row").first()).toContainText("Urgent fix");
  await say(page, "The other two moved back, and the queue shows that they were held up.");
  await page.getByRole("button", { name: "Freeze merging" }).click();
  await page.getByRole("dialog").getByRole("textbox", { name: "Reason" }).fill("The landlord visits today");
  await page.getByRole("dialog").getByRole("button", { name: "Freeze merging" }).click();
  await expect(page.getByText("Merging is frozen")).toBeVisible();
  expect(await s.machine.work()).toBe(true);
  await expect(page.locator(".queue-line .row").first()).toContainText("It merges when the freeze ends");
  await say(page, "During a freeze, tests go on and nothing merges. The fix has passed and waits.");
  await page.screenshot({ path: "../evidence-out/queue-frozen.png" });
  await page.getByRole("button", { name: "End freeze" }).click();
  await expect(page.locator(".queue-line .row")).toHaveCount(2);
  await say(page, "The freeze ended, and the fix merged at once.");

  await page.getByRole("button", { name: "Pause merge queue" }).click();
  await page.getByRole("dialog").getByRole("textbox", { name: "Reason" }).fill("The build machine is being replaced");
  await page.getByRole("dialog").getByRole("button", { name: "Pause merge queue" }).click();
  await expect(page.getByText("This queue is paused")).toBeVisible();
  await say(page, "Paused: nothing new is tested or merged, and everyone keeps their place.");
  await page.getByRole("button", { name: "Resume merge queue" }).click();
  await expect(page.getByText("This queue is paused")).toBeHidden();
  await page.getByRole("link", { name: "Tidy the lobby" }).click();
  await page.getByRole("button", { name: "Remove from merge queue" }).click();
  await page.getByRole("dialog").getByRole("textbox", { name: "Reason" }).fill("Waits for the new carpet");
  await page.getByRole("dialog").getByRole("button", { name: "Remove from merge queue" }).click();
  await expect(page.locator(".queue-why")).toContainText("Waits for the new carpet");
  await say(page, "Anyone with write access can take an entry out. Its pull request stays open.");

  await open(page, s.queue);
  await page.getByRole("link", { name: "Settings" }).click();
  await page.getByRole("spinbutton", { name: "Largest group" }).fill("4");
  await page.getByLabel("Why").fill("Many small changes arrive at once");
  await say(page, "How the queue works is a rule, so a person sets it and says why.");
  await page.getByRole("button", { name: "Save settings" }).click();
  await expect(page.getByText("Settings saved")).toBeVisible();
  await page.getByRole("link", { name: "Measures" }).click();
  await expect(page.getByText("Usual time from queued to merged")).toBeVisible();
  await say(page, "The queue measures itself: how long merging takes, what fails, and what it costs.");
  await page.screenshot({ path: "../evidence-out/queue-measures.png", fullPage: true });
  // One stays in line, so that the check of every view sees a queue with someone in it.
  await expect.poll(async () => (await s.boss.use("queue_get", { repo: s.code.id })).entries.length).toBe(1);
  s.code.remove();
});

test("a stack lands in one move, and an unreliable check is tried again and shown", { tag: "@film" }, async ({ page, request }) => {
  const s = await start(request, "garden", { most: 2, retries: 1 });
  const beds = await s.propose("beds", "Dig the beds", { "pages/beds.sh": "echo beds\n" });
  const roses = await s.propose("roses", "Plant roses in the beds", { "pages/roses.sh": "sh pages/beds.sh | grep -q beds\n" }, "beds", "beds");
  await signIn(page);
  await open(page, s.queue);
  await say(page, "Roses need beds. The second pull request builds on the first, and both are queued as one.");
  await s.boss.use("queue_add", { pull: roses.id, head: roses.head, stack: true });
  await expect(page.getByText("Stack of 2")).toBeVisible();
  await say(page, "They are tested together and land together, or not at all.");
  expect(await s.machine.work({ fails: true })).toBe(false);
  await expect(page.getByText("Failed, being tried again")).toBeVisible();
  await say(page, "The network went away, so the check failed. It gets one more try, on the same contents.");
  await page.getByRole("link", { name: roses.title }).click();
  expect(await s.machine.work()).toBe(true);
  await expect(page.getByText("Unreliable: failed, then passed")).toBeVisible();
  await expect(page.getByText("Merged", { exact: true }).first()).toBeVisible();
  await say(page, "This time it passed, and the stack merged. The check is marked as unreliable, and both tries stay on record.");
  await page.screenshot({ path: "../evidence-out/queue-stack.png", fullPage: true });
  for (const p of [beds, roses]) expect((await s.boss.use("pulls_get", { pull: p.id })).pull.state).toBe("merged");
  expect(s.code.read("main", "pages/roses.sh")).toContain("beds");
  // What landed is one step from where it was tested (NAV-1).
  await page.getByRole("complementary", { name: "Details" }).getByRole("link").last().click();
  await expect(page).toHaveURL(/\/code\/[^/]+\/commit\//);
  await expect(page.getByRole("heading", { level: 1 })).toContainText(roses.title);
  await look(page);
  s.code.remove();
});

/** Adds up prices. Each time it says which seed it used, and it repeats those that failed. */
const prices: Files = {
  "total.sh": "echo $(($1 + $1))\n",
  "check.sh": `
again=$(cut -f2 "$CASES")
bad=0
{
  echo '<testsuite name="total">'
  for seed in $again \${SEED:-3}; do
    if [ "$(sh total.sh $seed)" = $((seed * 2)) ]; then why=; else why='<failure message="The total is wrong"/>'; bad=1; fi
    echo "<testcase name=\\"adds up\\"><properties><property name=\\"seed\\" value=\\"$seed\\"/></properties>$why</testcase>"
  done
  echo '</testsuite>'
} >results.xml
exit $bad
`,
};
const adding = `
name = "Test"
about = "Adds up prices."
on = [{ event = "queue.testing" }]
[[steps]]
id = "test"
run = "sh check.sh"
check = "test"
keep = [{ path = "results.xml", format = "junit" }]
`;

test("a test that failed once has to pass, and leaving it out does not help", { tag: "@film" }, async ({ page, request }) => {
  const s = await start(request, "prices", { retries: 1 }, prices, adding);
  // Three and three are nine with this change.
  const p = await s.propose("square", "Work out totals faster", { "total.sh": "echo $(($1 * $1))\n" });
  await s.boss.use("queue_add", { pull: p.id, head: p.head });
  await signIn(page);
  await open(page, s.queue);
  await say(page, "This change adds up prices in a new way. Its test tries prices, and writes down which ones.");
  expect(await s.machine.work()).toBe(false);
  await expect(page.getByText("Failed, being tried again")).toBeVisible();
  await say(page, "It fails with the price 3. Another price could pass by luck, so the queue tries exactly that one again.");
  expect(await s.machine.work()).toBe(false);
  await page.getByRole("link", { name: p.title }).click();
  await expect(page.locator(".queue-why")).toContainText("test failed");
  await say(page, "It fails again, and the change leaves the queue.");

  await say(page, "Its author does not fix it, and takes the test away instead.");
  const head = s.code.push("square", { "check.sh": "echo '<testsuite name=\"total\"/>' >results.xml\n" }, "Remove a slow test");
  await expect.poll(async () => (await s.boss.use("pulls_get", { pull: p.id })).pull.head).toBe(head);
  await page.reload();
  await page.getByRole("button", { name: "Queue again" }).click();
  expect(await s.machine.work()).toBe(true);
  await open(page, s.queue);
  await page.getByRole("list", { name: "Just now" }).getByRole("link", { name: p.title }).first().click();
  await expect(page.locator(".queue-why")).toContainText("without trying again what failed before");
  await expect(page.getByText("Try 1 passed, but left tests out")).toBeVisible();
  await say(page, "The check says it passed. The queue sees that the failed test never ran, so the pass does not count.");
  await page.screenshot({ path: "../evidence-out/queue-untried.png", fullPage: true });
  await page.getByRole("button", { name: "Accept lost tests" }).click();
  await expect(page.getByRole("dialog")).toContainText("total > adds up");
  await say(page, "Only someone who manages this place can accept that the test is gone, with a reason that is kept.");
  await page.screenshot({ path: "../evidence-out/queue-accept.png" });
  await page.getByRole("dialog").getByRole("button", { name: "Close" }).last().click();

  await say(page, "Here it is better to bring the test back and fix the change.");
  const fixed = s.code.push("square", { ...prices, "total.sh": "echo $(($1 * 2))\n" }, "Double it, and test that");
  await expect.poll(async () => (await s.boss.use("pulls_get", { pull: p.id })).pull.head).toBe(fixed);
  await page.reload();
  await page.getByRole("button", { name: "Queue again" }).click();
  expect(await s.machine.work()).toBe(true);
  await open(page, s.queue);
  await expect(page.getByRole("list", { name: "Just now" }).getByRole("listitem").first()).toContainText("Merged");
  expect(s.code.read("main", "total.sh")).toContain("* 2");
  await say(page, "The price that failed was tried first, it passed, and the change merged.");
  s.code.remove();
});

const trying = (on: string) => `
name = "Prices"
about = "Tries prices, and writes down how each one went."
on = [{ event = "branch.moved", when = "event.data.branch != 'main'" }${on}]
[[steps]]
id = "prepare"
run = "true"
[[steps]]
id = "try"
run = "sh check.sh"
needs = ["prepare"]
keep = [{ path = "results.xml", format = "junit" }]
`;

test("what a machine can show is shown again for what lands, and what a person read carries over", { tag: "@film" }, async ({ page, request }) => {
  const s = await start(request, "lamp-till", { retries: 1 }, { ...prices, "total.sh": "echo $(($1 * 2))\n" });
  const { id: workflow } = await s.boss.use("workflows_save", { place: `repo:${s.code.id}`, text: trying("") });
  await s.boss.use("workflows_turn_on", { workflow });
  const p = await s.propose("add", "Add prices instead of doubling", { "total.sh": "echo $(($1 + $1))\n" });
  const claims = async (text: string) => (await s.boss.use("evidence_add_claim", { on: `pull:${p.id}`, text })).id as string;
  const claim = await claims("The total is right for every price that is tried");
  await s.boss.use("evidence_link", { repo: s.code.id, claim, check: "JUnit/adds up", reading: "Each price is added twice, and compared." });
  const words = await claims("The code reads better than before");
  const reader = await Agent.at(request, "Reader", `repo:${s.code.id}`);
  await reader.use("evidence_review_claim", { on: `pull:${p.id}`, claim: words, holds: true, why: "I read both versions." });
  expect(await s.machine.work()).toBe(true);
  expect(await s.machine.work()).toBe(true);
  // The branch moves on meanwhile, and from now on it asks for evidence.
  const [old] = (await s.boss.use("code_rules", { repo: s.code.id })).rules;
  const rule = (more: object) => asSam(request, "code_set_rule", { repo: s.code.id, id: old.id, rule: { pattern: "main", ...more }, reason: "Prices have to be proved." });
  await rule({});
  s.code.push("main", { "about.txt": "We sell lamps\n" }, "Say what the shop sells");
  await rule({ queue: true, checks: ["test"], evidence: [{ paths: [], at_least: "tested" }] });

  await signIn(page);
  await open(page, s.queue);
  await say(page, "This branch asks for evidence. One pull request has some: a test tried prices, and someone read the code.");
  await page.getByRole("button", { name: "Add to merge queue" }).first().click();
  await page.getByRole("combobox", { name: "Pull request" }).fill("Add prices");
  await page.getByRole("option", { name: /Add prices/ }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Add to merge queue" }).click();
  await expect(page.getByRole("dialog")).toContainText("nothing makes this evidence again");
  await say(page, "It cannot enter. The queue lands a combined version, and nothing would try the prices again on that one.");
  await page.screenshot({ path: "../evidence-out/queue-evidence-refused.png" });
  await s.boss.use("workflows_save", { workflow, text: trying(`, { event = "queue.testing" }`) });
  await say(page, "Now the workflow that tries prices starts for the queue too, and the pull request can enter.");
  await page.getByRole("dialog").getByRole("button", { name: "Add to merge queue" }).click();
  await expect(page.getByRole("heading", { level: 1 })).toContainText(p.title);
  expect(await s.machine.work()).toBe(true);
  expect(await s.machine.work()).toBe(true);
  await expect(page.locator(".queue-why")).toContainText("still being made again");
  await say(page, "The check passed on what will land. The queue still waits for the prices to be tried there.");
  await page.screenshot({ path: "../evidence-out/queue-evidence-again.png", fullPage: true });
  expect(await s.machine.work()).toBe(true);
  await expect(page.getByText("Merged as").first()).toBeVisible();
  await say(page, "They were tried again and passed, so it merged.");

  await page.getByRole("link", { name: `Evidence for #${p.id}` }).click();
  const [tried, read] = [page.locator(".claim").filter({ hasText: "for every price" }), page.locator(".claim").filter({ hasText: "reads better" })];
  await expect(tried).toBeVisible();
  await expect(tried).not.toContainText("About the change by itself");
  await expect(read).toContainText(`About the change by itself, at ${p.head.slice(0, 7)}`);
  // Captions are at the bottom.
  await read.evaluate((e) => e.scrollIntoView({ block: "start" }));
  await say(page, "The test describes what merged. What the reader said is about the change by itself, and the label says so.");
  await page.screenshot({ path: "../evidence-out/queue-evidence-carried.png", fullPage: true });
  await look(page);
  s.code.remove();
});

test("an agent holds the queue up for a day at most, and only a person makes that longer", { tag: "@film" }, async ({ page, request }) => {
  const s = await start(request, "chandlery", { most: 1, least: 1, wait_minutes: 0 });
  const p = await s.propose("rope", "Sell rope", { "pages/rope.sh": "echo rope\n" });
  const agent = await Agent.at(request, "Night watch", `repo:${s.code.id}`);
  await s.boss.use("access_give", { place: `repo:${s.code.id}`, to: { member: agent.id }, level: "manage" });
  const hours = (n: number) => Date.now() + n * 3_600_000;
  const pause = (n: number) => agent.use("queue_pause", { repo: s.code.id, until: hours(n), reason: "Two tests failed for no reason I can find" });

  await signIn(page);
  await open(page, s.queue);
  await say(page, "An agent looks after this queue at night. It may pause it, but not for long.");
  await expect(pause(30)).rejects.toThrow("24 hours from now");
  await pause(3);
  await s.boss.use("queue_add", { pull: p.id, head: p.head });
  const paused = page.getByRole("status").filter({ hasText: "This queue is paused" });
  await expect(paused).toContainText("Night watch");
  await expect(paused).toContainText("Only a person can make it longer.");
  await say(page, "It asked for 30 hours and was refused. It got 3. Everyone sees who paused it, why, and until when.");
  await page.screenshot({ path: "../evidence-out/queue-paused-by-agent.png" });
  await expect(pause(10)).rejects.toThrow();
  await say(page, "It cannot make its own pause longer. Sam can, and then stands behind it.");
  await page.getByRole("button", { name: "Extend pause" }).click();
  await page.getByRole("dialog").getByRole("textbox", { name: "Reason" }).fill("I want to see those tests myself in the morning");
  await page.getByRole("dialog").getByRole("button", { name: "Extend pause" }).click();
  await expect(paused).toContainText("I want to see those tests myself");
  await expect(paused).not.toContainText("Night watch");
  await say(page, "Now it is Sam's pause, with Sam's reason.");
  await page.getByRole("button", { name: "Resume merge queue" }).click();
  await expect(paused).toBeHidden();
  await expect(page.getByText("No agent can do so again until")).toBeVisible();
  await expect(pause(1)).rejects.toThrow("less than a day ago");
  await say(page, "The queue goes on. For a day no agent can stop it again, unless a person lets them.");
  await page.screenshot({ path: "../evidence-out/queue-agents-wait.png" });
  await page.getByRole("button", { name: "Let agents pause again" }).click();
  await expect(page.getByText("No agent can do so again until")).toBeHidden();
  await pause(1);
  await expect(paused).toContainText("Night watch");
  await say(page, "Sam lets them, once. How long an agent's pause can last is in the queue's settings, which only a person changes.");
  await agent.use("queue_resume", { repo: s.code.id });
  expect(await s.machine.work()).toBe(true);
  s.code.remove();
});

test("a rule and the queue say when nothing runs a check", async ({ page, request }) => {
  const s = await start(request, "vineyard", { most: 1, least: 1, wait_minutes: 0 });
  await signIn(page);
  await open(page, "code/vineyard/rules");
  await expect(page.getByText("Everything goes in through the merge queue.")).toBeVisible();
  await expect(page.getByText("No workflow here has a step")).toHaveCount(0);
  await page.getByRole("button", { name: "Change", exact: true }).first().click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("textbox", { name: "Checks that have to pass" }).fill("test\nlicences");
  await expect(dialog.getByText("No workflow here has a step with the check licences.")).toBeVisible();
  await expect(dialog.getByText("the check test")).toHaveCount(0);
  await dialog.getByText("No workflow here has a step").scrollIntoViewIfNeeded();
  await page.screenshot({ path: "../evidence-out/rule-nobody-gives.png" });
  await dialog.getByRole("textbox", { name: /Why/ }).fill("Every package needs a licence we know");
  await dialog.getByRole("button", { name: "Save rule" }).click();
  await expect(dialog).toBeHidden();
  await expect(page.getByText("No workflow here has a step with the check licences.")).toBeVisible();

  const p = await s.propose("pears", "Sell pears", { "pages/pears.sh": "echo pears\n" });
  await s.boss.use("queue_add", { pull: p.id, head: p.head });
  await open(page, s.queue);
  const said = page.getByRole("status").filter({ hasText: "Nothing runs licences" });
  // The run of the other check has begun, and this one is still missing.
  await expect(said).toBeVisible();
  await page.screenshot({ path: "../evidence-out/queue-nobody-tests.png" });
  await said.getByRole("link", { name: "Workflows" }).click();
  await expect(page).toHaveURL(/workflows\/all/);
  await page.goBack();
  await said.getByRole("link", { name: "The branch's rules" }).click();
  await expect(page.getByText("No workflow here has a step with the check licences.")).toBeVisible();
  s.code.remove();
});

test("the page of a pull request says that the queue took it out, and why", async ({ page, request }) => {
  const s = await start(request, "newsstand", { most: 1, least: 1, wait_minutes: 0, retries: 0 });
  const p = await s.propose("broken", "Show the stock", { "pages/stock.sh": "exit 1\n" });
  await signIn(page);
  await open(page, `pulls/${p.id}`);
  await page.getByRole("button", { name: "Add to merge queue" }).click();
  await expect(page.getByText("The merge queue is testing it").first()).toBeVisible();
  await s.machine.workUntil(async () => (await s.boss.use("pulls_get", { pull: p.id })).pull.state === "open");
  await expect(page.locator("#needed")).toContainText("The merge queue took it out.");
  // Its commits are the same, so a person decides whether it is worth another try.
  await expect(page.locator("#needed").getByRole("button", { name: "Add to merge queue" })).toBeVisible();
  await page.getByRole("link", { name: "History" }).click();
  await expect(page.getByText("The merge queue took it out.").last()).toBeVisible();
  await page.screenshot({ path: "../evidence-out/pull-left-queue.png", fullPage: true });
});
