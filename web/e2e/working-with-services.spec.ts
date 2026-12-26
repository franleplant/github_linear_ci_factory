import type { Page } from "@playwright/test";
import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { Keys, mail, signUp } from "./person";
import { Agent, open, org, signIn } from "./product";
import { Service, signed } from "./service";

const filming = process.env.RECORD === "1";
const issue = { organization: "shop", issue: "4711" };
const script: Line[] = [
  { thought: "I look at the error itself first.", uses: [["use", { operation: "@sentry.get_issue", input: issue }]] },
  {
    thought: "It began with release 2.14, when a cart has no address.",
    uses: [
      ["use", { operation: "tickets.create", input: { team: "store", title: "Checkout fails when a cart has no address" } }],
      ["use", { operation: "@sentry.resolve_issue", input: issue }],
      ["remember", { text: "Checkout reads the address before it checks that there is one." }],
    ],
  },
  {
    uses: [
      ["finish", { outcome: "done", summary: "Checkout fails since release 2.14 when a cart has no address. I opened a ticket for it.", not_done: ["Marking it as resolved in Sentry, which I may not do"] }],
    ],
  },
];
/** A person with an account of their own, because only a person can accept what an agent remembers. */
async function join(page: Page, owner: Agent, name: string, email: string): Promise<void> {
  await Keys.on(page);
  await owner.use("access_invite", { email, role: "admin", place: "team:store", level: "manage" });
  await page.goto(/http\S+\/join\/\S+/.exec((await mail(email, /invited you/)).body)?.[0] ?? "");
  await say(page, `${name} looks after the shop. She joins with an account of her own.`);
  await signUp(page, name, email);
  await page.getByRole("button", { name: `Join ${org}` }).click();
  await expect(page.getByRole("navigation", { name: "Main screens" }).first()).toBeVisible();
}
const SECRET = "the-client-secret-that-sentry-shows";

test("an error in Sentry starts an agent, which uses only what it was allowed there", { tag: "@film" }, async ({ page, request }) => {
  const mind = new Mind((turn) => script[Math.min(turn, script.length - 1)] as Line, filming ? 5000 : 200);
  const sentry = new Service(() => ({ id: "4711", title: "TypeError: address is undefined", culprit: "checkout/address", count: "312", firstRelease: { version: "2.14" } }));
  const owner = Agent.owner(request);
  let provider: { id: string } | undefined;
  try {
    const address = await mind.start();
    const costs = { input: 1, output: 5 };
    provider = await owner.use("providers_connect", { kind: "compatible", name: "Models for errors", address, models: [{ name: "watcher-large", context: 100_000, output: 4000, costs }] });
    await owner.use("access_create_team", { handle: "store", name: "Store" });
    const at = await sentry.start();

    await join(page, owner, "Rosa Lind", "rosa@example.com");
    await open(page, "agents/connections");
    await say(page, "The shop's errors are in Sentry. Rosa connects it, so that agents can look at them.");
    await page.getByRole("button", { name: "Connect Sentry" }).click();
    const form = page.getByRole("dialog");
    await form.getByLabel("Key", { exact: true }).fill("a-key-made-in-sentry");
    await form.getByLabel("Address").fill(at);
    await form.getByRole("button", { name: "Connect", exact: true }).click();
    await expect(page.getByRole("heading", { name: "Sentry", exact: true, level: 1 })).toBeVisible();
    await expect(page.getByRole("checkbox", { name: "get_issue" })).toBeChecked();
    await expect(page.getByRole("checkbox", { name: "resolve_issue" })).not.toBeChecked();
    await say(page, "Agents can read there. What changes something in Sentry stays off until Rosa allows it.");
    await page.getByRole("button", { name: "Enter the secret" }).click();
    await page.getByRole("dialog").getByLabel("Secret").fill(SECRET);
    await page.getByRole("dialog").getByRole("button", { name: "Save" }).click();
    await expect(page.getByText("It has not said yet that anything happened there.")).toBeVisible();
    await say(page, "With this secret, Plumbline knows that a message really comes from Sentry.");
    await page.screenshot({ path: "../evidence-out/connection.png", fullPage: true });

    const agent = await owner.use("agents_save", {
      text: 'name = "Error watcher"\nabout = "Looks at new errors"\nmodel = "watcher-large"\ninstructions = "Find out what an error is about, and open a ticket."\nmemory = true\ntools = ["tickets.*", "@sentry.*"]\nmay = { write = ["team:store"] }\nlimits = { dollars = 1 }',
    });
    const work = await owner.use("workflows_save", {
      place: "team:store",
      text: `name = "Look at new errors"
[[on]]
event = "connection.received"
place = "connection:sentry"
when = "event.data.kind == 'issue.created'"
[may]
write = ["team:store"]
read = ["connection:sentry"]
when_untrusted = ["tickets.create", "@sentry.*"]
[[steps]]
id = "look"
name = "Look at the error"
agent = { agent = "Error watcher", task = "Look at Sentry issue {{ event.data.body.data.issue.id }}." }`,
    });
    await owner.use("workflows_turn_on", { workflow: work.id });
    await open(page, `agents/w/${work.id}`);
    await expect(page.getByText("Look at the error").first()).toBeVisible();
    await say(page, "This workflow starts whenever Sentry reports a new error, and gives it to an agent.");
    await page.getByRole("button", { name: /^Starts with/ }).click();
    await expect(page.getByLabel("What happens there")).toHaveValue("issue.created");
    await look(page);

    await page.getByRole("navigation", { name: "Main screens" }).getByRole("link", { name: "Agents" }).click();
    await say(page, "Now a customer's checkout fails, and Sentry says so.");
    const body = JSON.stringify({ action: "created", data: { issue: { id: "4711" } } });
    const tell = (secret: string) =>
      request.post(`/connections/${org}/sentry`, {
        headers: { "content-type": "application/json", "sentry-hook-resource": "issue", "request-id": "1", "sentry-hook-signature": signed(secret, body) },
        data: Buffer.from(body),
      });
    expect((await tell("somebody-elses-long-secret")).status()).toBe(401);
    expect((await tell(SECRET)).ok()).toBe(true);
    // Sentry sends it again if it is not sure. It counts once.
    expect((await tell(SECRET)).ok()).toBe(true);

    const lane = page.locator(".lane").filter({ hasText: "Look at new errors" });
    await lane.locator(".work-open").first().click();
    const run = page.getByRole("dialog");
    await expect(run.getByText("Done", { exact: true })).toBeVisible({ timeout: filming ? 60_000 : 15_000 });
    await expect(run).toContainText("I opened a ticket for it");
    await say(page, "The agent read the error in Sentry and opened a ticket.");
    await run.getByRole("button", { name: "Show its record" }).click();
    await run.getByText("has not allowed this tool").first().scrollIntoViewIfNeeded();
    await look(page);
    await say(page, "It also tried to mark the error as resolved. Nobody allowed that, so it was refused.");
    await page.keyboard.press("Escape");
    expect(sentry.heard.map((h) => h.method)).toEqual(["GET"]);
    expect(sentry.heard[0]?.key).toBe("Bearer a-key-made-in-sentry");
    expect(JSON.stringify(mind.heard)).not.toContain("a-key-made-in-sentry");
    expect((await owner.use("runs_list", { place: "team:store" })).items).toHaveLength(1);

    await open(page, `agents/a/${agent.agent.id}`);
    const memory = page.locator("details.folded").filter({ has: page.getByRole("heading", { name: "Memory" }) });
    await expect(memory.getByText("before it checks that there is one")).toBeVisible();
    await memory.scrollIntoViewIfNeeded();
    await say(page, "It wrote down what it learned. Because that came from outside, a person decides whether to rely on it.");
    await page.screenshot({ path: "../evidence-out/agent-memory.png", fullPage: true });
    await memory.getByRole("button", { name: "Accept" }).click();
    await expect(memory.getByText("Accepted by")).toBeVisible();
    await say(page, "Rosa read it and accepts it. The agent starts its next task knowing this.");
    await owner.use("workflows_pause", { workflow: work.id });
  } finally {
    // Agents of other scripts must not ask a model that is gone.
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    mind.stop();
    sentry.stop();
  }
});

test("a person adds a ready-made workflow and finds an ordinary one that is theirs to change", async ({ page, request }) => {
  await Agent.owner(request).use("access_create_team", { handle: "plans", name: "Plans" });
  await signIn(page);
  await open(page, "agents/ready");
  const card = page.getByRole("listitem").filter({ hasText: "Break down a goal into tickets" });
  await expect(card).toBeVisible();
  await page.screenshot({ path: "../evidence-out/ready-made.png", fullPage: true });
  await card.getByRole("button").click();
  const form = page.getByRole("dialog");
  await form.getByLabel("Team").selectOption({ label: "Plans" });
  await form.getByRole("button", { name: "Add", exact: true }).click();
  await expect(page.getByRole("button", { name: "Turn on" })).toBeVisible();
  await page.screenshot({ path: "../evidence-out/ready-made-added.png", fullPage: true });
  await open(page, "agents/connections");
  await expect(page.getByRole("button", { name: "Connect GitHub" })).toBeVisible();
  await page.screenshot({ path: "../evidence-out/connections.png", fullPage: true });
});
