import { expect, look, say, test } from "../film";
import { Project } from "../git";
import { member } from "../person";
import { Agent, asSam, open, org } from "../product";
import { Service, signed } from "../service";
import { Cast, IMAGE, Runner, after, eventually, onScreen, openShop, plain, plan, run, shopFiles, use } from "./workshop";

const files = shopFiles();
const cart = (files["src/cart.js"] ?? "").replace("sum + line.price", "sum + line.price * line.count");
/** Two teas that cost the same become one line. No test looked at that. */
const FASTER = cart.replace("line.name === tea.name", "line.price === tea.price");
const CHECK = "teas that cost the same stay apart";
const TEST = `
test("${CHECK}", () => {
  const cart = add(add([], { name: "Assam", price: 400 }), { name: "Ceylon", price: 400 });
  assert.deepEqual(cart.map((line) => line.name), ["Assam", "Ceylon"]);
});
`;
const CLAIM = "Teas that cost the same stay two lines in the cart.";
/** Seconds that the tests of the shop take, so that a line forms and lasts while a person reads. A film is slower. */
const LONG = process.env.RECORD === "1" ? 40 : 15;
const CHECKS = `name = "Check"
about = "Tests the shop."
on = [{ event = "pull.tried" }, { event = "queue.testing" }]
[may]
reach = ["registry.npmjs.org"]

[[steps]]
id = "test"
name = "Test"
image = "${IMAGE}"
run = """
mkdir -p out
sleep ${LONG}
node --test --test-reporter=spec --test-reporter-destination=stdout --test-reporter=junit --test-reporter-destination=out/tests.xml
"""
check = "test"
keep = [{ path = "out/tests.xml", format = "junit" }]
`;
const SECRET = "the-secret-that-pagerduty-shows-once";

test("J10: an incident is investigated", { tag: "@film" }, async ({ page, request, browser }) => {
  const nora = await member(browser, "Nora Vidal");
  const shop = await openShop(request, "night-shop", { "src/cart.js": cart, ".forge/workflows/check.toml": CHECKS });
  const { boss, repo, team } = shop;
  await boss.use("access_add_to_team", { team, member: nora.id });
  await boss.use("access_give", { place: `repo:${repo}`, to: { member: nora.id }, level: "manage" });

  // A change of yesterday, that passed every test there was, and others that wait in line now.
  const ben = await Agent.at(request, "Ben Ode", `repo:${repo}`);
  const own = new Project("night-shop", "ben", ben.token);
  const propose = async (branch: string, title: string, change: Record<string, string>) => {
    own.git("fetch", "-q", "origin", "main");
    own.git("checkout", "-q", "-B", branch, "origin/main");
    const head = own.commit(title, change);
    own.git("push", "-q", "origin", branch);
    const { pull } = await ben.use("pulls_create", { unsure: {}, repo, branch, title, description: title });
    return { id: pull.id as number, head, title };
  };
  const guilty = await propose("faster-cart", "Find a tea in the cart faster", { "src/cart.js": FASTER });
  await ben.use("pulls_merge", { pull: guilty.id, head: guilty.head });
  await asSam(request, "code_set_rule", { repo, rule: { pattern: "main", push: "nobody", queue: true, checks: ["test"], approvals: 1 }, reason: "What reaches customers was tested." });

  const pagerduty = new Service(() => ({ incident: { id: "Q7", title: "Wrong orders", status: "triggered", urgency: "high", body: { details: "Customers get one tea twice, and the other not at all. 14 orders since 21:40." } } }));
  const at = await pagerduty.start();
  await asSam(request, "connections_connect", { service: "pagerduty", key: "a-key-made-in-pagerduty", address: at, secret: SECRET });
  await asSam(request, "queue_set", { repo, most: 1, least: 1, wait_minutes: 0, retries: 0, reason: "One after another, so that each is tested as it lands." });

  const seen: Record<string, string> = {};
  let revert = 0;
  const made = { ticket: "", channel: "" };
  const says = new Cast(boss, "night-large", [
    {
      when: "You help people who are dealing with an incident",
      says: [
        (_, told) => {
          made.channel = after(told, /channel:([a-z0-9]+)/);
          made.ticket = after(told, /ticket:([a-z0-9]+)/);
          return { uses: [plan("Find what changed", "Make it happen", "Propose the smallest step"), use("@pagerduty.get_incident", { incident: "Q7" }), use("chat.join_channel", { channel: made.channel }), use("chat.post", { conversation: `channel:${made.channel}`, text: "I am looking at what changed before 21:40." }), use("pulls.list", { repo, finished: true })] };
        },
        { thought: "One change went out shortly before, and it is about the cart. I look at it.", uses: [use("pulls.diff", { pull: guilty.id, path: "src/cart.js" }), run(`git clone -q $FORGE_URL/git/$FORGE_ORG/night-shop . && cat >> test/cart.test.js <<'END'\n${TEST}END\nnode --test 2>&1 | tail -25`)] },
        (last) => {
          seen.broken = last;
          return { thought: "It happens: a tea is found by its price. Now without that change.", uses: [plan("✓ Find what changed", "✓ Make it happen", "Propose the smallest step"), use("pulls.revert", { pull: guilty.id, reason: "Teas that cost the same became one line in the cart, so customers got one of them twice." })] };
        },
        (last) => {
          revert = Number(after(plain(last), /"id":\s*(\d+)/));
          return { uses: [run(`git stash -q && git fetch -q origin revert-${guilty.id} && git checkout -q -B revert-${guilty.id} FETCH_HEAD && git stash pop -q && node --test 2>&1 | tail -14 && git commit -qam 'Keep teas that cost the same apart' && git push -q origin HEAD`)] };
        },
        (last) => {
          seen.repaired = last;
          return { uses: [use("evidence.add_claim", { on: `pull:${revert}`, text: CLAIM })] };
        },
        (last) => ({ uses: [use("evidence.link", { repo, claim: after(plain(last), /"id":\s*"([a-z0-9-]+)"/), check: `JUnit/${CHECK}`, reading: "Two teas of 4.00 are two lines. This fails on what customers have now, and passes with this change." })] }),
        () => ({ uses: [use("chat.post", { conversation: `channel:${made.channel}`, text: `I am quite sure that pull:${guilty.id} did it. It finds a tea in the cart by its price, so two teas that cost the same became one. A test for that fails on main, and passes in pull:${revert}, which takes the change back. Someone has to approve that.` })] }),
        { uses: [plan("✓ Find what changed", "✓ Make it happen", "✓ Propose the smallest step"), ["finish", { outcome: "done", summary: "A change to how the cart finds a tea made two teas one. I proposed to take it back, with a test that shows it.", tests: "passed" }]] },
      ],
    },
  ]);
  await says.start();
  const text = `name = "Detective"
about = "Finds out what caused an incident"
model = "night-large"
tools = ["chat.*", "pulls.*", "tickets.*", "evidence.*", "@pagerduty.*"]
hands = ["read", "change", "run"]
instructions = """
You help people who are dealing with an incident. They have little time.
Find what changed shortly before it began, and make the problem happen with a test. If taking a change back repairs it,
propose that, with the test as evidence. A person decides.
"""
[machine]
image = "${IMAGE}"
[may]
read = ["connection:pagerduty"]
write = ["team:${team}", "repo:${repo}"]
[limits]
dollars = 5
`;
  const { agent } = await boss.use("agents_save", { text });
  const { id: workflow } = await boss.use("workflows_save", {
    place: `team:${team}`,
    text: `name = "Look into an alert"
about = "Opens a ticket and a channel for each alert, and has an agent look for the cause"
[[on]]
event = "connection.received"
place = "connection:pagerduty"
when = "event.data.kind == 'incident.triggered'"

[limits]
dollars = 5
minutes = 60

[may]
read = ["org", "connection:pagerduty"]
write = ["team:${team}", "repo:${repo}"]
when_untrusted = ["tickets.create", "chat.create_channel", "chat.join_channel", "chat.post", "code.push", "pulls.revert", "evidence.add_claim", "evidence.link", "@pagerduty.*"]

[[steps]]
id = "ticket"
name = "Open a ticket"
act = { op = "tickets.create", input = { team = "${team}", type = "bug", priority = 0, title = "Incident: {{ event.data.body.event.data.title }}" } }

[[steps]]
id = "channel"
name = "Open a channel"
act = { op = "chat.create_channel", input = { name = "incident-{{ event.data.body.event.data.id }}", purpose = "{{ event.data.body.event.data.title }}", teams = ["${team}"] } }

[[steps]]
id = "look"
name = "Look for the cause"
agent = { agent = "${agent.id}", task = "PagerDuty incident {{ event.data.body.event.data.id }}. Its ticket is ticket:{{ steps.ticket.output.id }}. People are in channel:{{ steps.channel.output.id }}, so tell them there what you find." }
`,
  });
  await boss.use("workflows_turn_on", { workflow });
  // It asks PagerDuty about the incident after it saw the shop's code, so someone has to say that it may.
  for (const from of [`repo:${repo}`, `team:${team}`]) await asSam(request, "workflows_allow_publishing", { from, workflow, to: "connection:pagerduty" });
  const runner = await Runner.start(boss, "org");
  try {
    await page.context().addCookies(nora.cookies);
    await open(page, "chat");
    await say(page, "It is late, and Nora looks after the shop. PagerDuty notices that customers get the wrong tea.");
    const body = JSON.stringify({ event: { id: "01E", event_type: "incident.triggered", resource_type: "incident", data: { id: "Q7", type: "incident", title: "Wrong orders" } } });
    const told = await request.post(`/connections/${org}/pagerduty`, { headers: { "content-type": "application/json", "x-webhook-id": "1", "x-pagerduty-signature": `v1=${signed(SECRET, body)}` }, data: Buffer.from(body) });
    expect(told.ok(), await told.text()).toBe(true);
    const channel = page.getByRole("link", { name: /incident-q7/i }).first();
    await expect(channel).toBeVisible({ timeout: 30_000 });
    await channel.click();
    await expect(page.getByText("I am looking at what changed before 21:40.")).toBeVisible({ timeout: 60_000 });
    await say(page, "A workflow opened a ticket and this channel. An agent is looking already, and says so.");
    const found = page.getByText("I am quite sure that").first();
    await expect(found).toBeVisible({ timeout: 120_000 });
    expect(seen.broken).toContain(`✖ ${CHECK}`);
    expect(seen.repaired).toContain(`✔ ${CHECK}`);
    await look(page);
    await say(page, "It found a change of the evening before, made the problem happen in a test, and proposes to take that change back.");

    // Others wait in line at the same time.
    const others: { id: number; head: string; title: string }[] = [];
    for (const [branch, file] of [["hours", "HOURS.md"], ["thanks", "THANKS.md"], ["press", "PRESS.md"]] as const) others.push(await propose(branch, `Write ${file}`, { [file]: "Open from 9 to 18.\n" }));
    const now = async (pull: number) => await boss.use("pulls_get", { pull });
    const asNora = onScreen(request, nora);
    for (const o of others) await asNora.use("pulls_approve", { pull: o.id, head: o.head });

    await page.locator("main").getByRole("link", { name: /Find a tea in the cart faster/ }).last().click();
    await expect(page.getByRole("heading", { level: 1 })).toContainText("Find a tea in the cart faster");
    await expect(page.getByText(CLAIM).first()).toBeVisible();
    await expect(page.getByText("The claim is supported on this version.")).toBeVisible({ timeout: 90_000 });
    await say(page, "Nora opens it. The first thing here is why it repairs the problem: two teas that cost the same stay two lines, and a test shows it.");
    await eventually(async () => (await now(others[2]?.id ?? 0)).needed.length, 240).toBe(0);
    await page.getByRole("button", { name: /^Approve/ }).first().click();
    await page.getByRole("dialog").getByRole("button", { name: /^Approve/ }).click();
    await say(page, "The agent cannot decide this. Nora approves.");
    for (const o of others) await ben.use("queue_add", { pull: o.id, head: o.head });
    await page.getByRole("button", { name: "Add to merge queue" }).click();
    await expect(page.getByText("In the merge queue").first()).toBeVisible();
    const entry = await boss.use("queue_entry", { pull: revert });
    await open(page, `queue/${repo}/line/main`);
    await expect(page.locator(".queue-line .row").first()).toBeVisible();
    await say(page, "Other changes wait in line. This one cannot wait for them.");
    await page.locator(".queue-line .row").last().getByRole("link").first().click();
    await page.getByRole("button", { name: "Change queue priority" }).click();
    const dialog = page.getByRole("dialog");
    await dialog.getByLabel("Priority").selectOption("urgent");
    await expect(dialog.getByRole("status")).toContainText("to 1.");
    await dialog.getByLabel("Reason").fill("Customers get the wrong tea.");
    await say(page, "She makes it an urgent fix. Before anything changes, the queue says what that costs the others.");
    await dialog.getByRole("button", { name: "Change queue priority" }).click();
    await expect(dialog).toBeHidden();
    await open(page, `queue/${repo}/line/main`);
    await expect(page.locator(".queue-line .row").first()).toContainText("Urgent fix");
    await say(page, "It is at the front now, and is tested exactly as it will land.");
    await eventually(async () => (await now(revert)).pull.state, 240).toBe("merged");
    expect((await boss.use("queue_entry", { entry: entry.entry.id })).entry.state).toBe("merged");
    shop.main.git("pull", "-q", "origin", "main");
    expect(shop.main.git("show", "HEAD:src/cart.js")).toContain("line.name === tea.name");
    expect(shop.main.git("show", "HEAD:test/cart.test.js")).toContain(CHECK);
    await open(page, `pulls/${revert}`);
    await expect(page.getByRole("heading", { name: "Why it merged" })).toBeVisible();
    await say(page, "It merged. What customers use has the repair, and a test that keeps this from happening again.");
    const ticket = await boss.use("tickets_get", { ticket: made.ticket });
    expect(ticket.ticket.title).toBe("Incident: Wrong orders");
    await say(page, "In this film scripts stood in for PagerDuty and for the model. The channel, the tests and the merge were real.");
  } finally {
    runner.stop();
    pagerduty.stop();
    await says.stop();
  }
});
