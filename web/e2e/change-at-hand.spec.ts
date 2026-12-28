// Someone who writes no code changes a workflow that is on, while runs of it wait for a person (WF-3, WF-4,
// WF-5, WF-19, NAV-14): each case is agreed to by itself, and what a change does is said before it counts.
import { expect, test } from "./film";
import { Mind } from "./mind";
import { member } from "./person";
import { Agent, asSam, open, org, toInbox } from "./product";

test.use({ video: "off", full: false });

test("a workflow that is on is changed without code, and each case is agreed to by itself", async ({ browser, request }) => {
  test.setTimeout(150_000);
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Kettle care", handle: "kettle-care", visibility: "organization" });
  const mind = new Mind(() => ({ uses: [["finish", { outcome: "done", summary: "The order was paid with 24 euros." }]] }), 100);
  const address = await mind.start();
  try {
    await boss.use("providers_connect", { kind: "compatible", name: "Kettle models", address, uses: ["agents"], models: [{ name: "kettle-large", context: 100000, output: 4000, costs: { input: 3, output: 15 } }] });
    await boss.use("agents_save", { text: 'name = "Kettle checker"\nabout = "Finds out what was paid"\nmodel = "kettle-large"\ninstructions = "Say what was paid."\nlimits = { dollars = 1 }\n' });
    const { id: ines, cookies } = await member(browser, "Ines Kettle");
    await asSam(request, "access_give", { place: "team:kettle-care", to: { member: ines }, level: "manage" });
    const cookie = cookies.map((c) => `${c.name}=${c.value}`).join("; ");
    const as = async (op: string, data: object) => {
      const r = await request.post(`/api/v1/${org}/${op}`, { data, headers: { cookie } });
      expect(r.ok(), `${op}: ${await r.text()}`).toBe(true);
      return (await r.json()).output;
    };
    const channel = (await as("chat.create_channel", { name: "kettle-refunds", teams: ["kettle-care"] })).id as string;
    const text = `name = "Kettle refunds"
on = [{ event = "ticket.labelled", when = "'kettle-refund' in event.about.new_labels" }]
may = { write = ["team:kettle-care", "channel:${channel}"] }

[[steps]]
id = "check"
name = "Find what was paid"
agent = { agent = "Kettle checker", task = "Look at {{ event.subject }}." }

[[steps]]
id = "tell"
name = "Tell the channel"
act = { op = "chat.post", input = { conversation = "channel:${channel}", text = "Agreed: {{ event.subject }}" } }
`;
    const { id } = await as("workflows.save", { place: "team:kettle-care", text });
    await as("workflows.turn_on", { workflow: id });
    const context = await browser.newContext({ viewport: { width: 1280, height: 860 } });
    await context.addCookies(cookies);
    const page = await context.newPage();
    page.setDefaultTimeout(20_000);

    // A question between two steps lets the second go on only after a yes, without a condition to write.
    await open(page, `workflows/w/${id}/text`);
    const saving = page.locator(".workflows-saving");
    await expect(saving).toHaveText("It is on. What you save is in force at once.");
    await page.getByRole("button", { name: "Add a step after Find what was paid" }).click();
    await page.getByRole("menuitem", { name: /^Question/ }).click();
    const panel = page.getByRole("complementary", { name: "Details" });
    await panel.getByLabel("Name", { exact: true }).fill("Someone agrees");
    await panel.getByLabel("Question", { exact: true }).fill("Pay this kettle back?");
    // An answer in other words is still the one that leads on.
    await panel.getByLabel("Answers to choose from").fill("Pay it back\nNo");
    const tells = page.locator(".node").last();
    await expect(tells).toContainText("if the answer is Pay it back");
    await tells.locator(".node-open").click();
    await expect(panel.getByLabel("Only if the answer to Someone agrees is")).toHaveValue("Pay it back");

    // What saving does is said before it, and can be taken back after it.
    await saving.getByText("See what changes").click();
    await expect(saving).toContainText("The step Someone agrees is new");
    await expect(saving).toContainText("every time if the answer is Pay it back");
    await expect(saving).toContainText("Runs that have started go on as they began.");
    await page.getByRole("button", { name: "Save workflow" }).click();
    await expect(page.getByText("Version 2 is in force. Runs that have started go on as they began.")).toBeVisible();

    // Two cases ask the same, and are two questions, each with what the agent found.
    const titles = ["The kettle leaks", "The kettle whistles too loudly", "The kettle is late"];
    for (const [i, title] of titles.entries()) {
      const t = await as("tickets.create", { team: "kettle-care", title });
      await as("tickets.update", { ticket: t.id, labels: [i < 2 ? "kettle-refund" : "late"] });
    }
    await expect.poll(async () => (await as("runs.list", { workflow: id })).items.filter((r: { state: string }) => r.state === "waiting").length, { timeout: 40_000 }).toBe(2);
    await open(page, "home");
    const rows = page.locator(".home-row").filter({ hasText: "Pay this kettle back?" });
    await expect(rows).toHaveCount(2);
    await rows.filter({ hasText: "The kettle leaks" }).getByRole("link").click();
    const one = page.getByRole("article", { name: "Pay this kettle back?" });
    await expect(one).toContainText("The kettle leaks");
    await expect(one).toContainText("The order was paid with 24 euros.");
    await one.getByRole("radio", { name: /^Pay it back/ }).check();
    await one.getByRole("button", { name: "Answer Pay it back" }).click();
    await expect(page.getByText("Answered: Pay it back")).toBeVisible();
    await toInbox(page);
    await expect(rows).toHaveCount(1);
    await expect(rows).toContainText("Pay this kettle back?");
    const said = async () => (await as("chat.read", { conversation: `channel:${channel}` })).messages.length;
    await expect.poll(said, { timeout: 20_000 }).toBe(1);

    // Its pages say in words what it did, why it did not start, and what a version changed.
    await open(page, `workflows/w/${id}`);
    await expect(page.getByRole("list", { name: "Runs" }).getByRole("link", { name: "The kettle leaks" })).toBeVisible();
    await open(page, `workflows/w/${id}/events`);
    await expect(page.getByText("It got late, and not kettle-refund.")).toBeVisible();
    await open(page, `workflows/w/${id}/versions`);
    await expect(page.getByRole("list", { name: "What changed" })).toContainText("The step Someone agrees is new");
    await expect(page.getByRole("button", { name: /^Someone agrees/ })).toBeVisible();
    await context.close();
  } finally {
    // Nothing of other scripts may be given a model that is gone.
    for (const w of (await boss.use("workflows_list", { place: "team:kettle-care" })).items) await boss.use("workflows_pause", { workflow: w.id });
    for (const x of (await boss.use("providers_list", {})).items.filter((x: { name: string }) => x.name === "Kettle models")) await boss.use("providers_disconnect", { provider: x.id });
    mind.stop();
  }
});
