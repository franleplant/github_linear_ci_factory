// One person looks through many questions of one kind on Now (NAV-2, NAV-14, WF-3): each with what was found out for
// it, the one that is unlike the others first, and none answered with the others that was not on screen.
import { expect, test } from "./film";
import { Mind } from "./mind";
import { member } from "./person";
import { Agent, asSam, open, org, toInbox } from "./product";

test.use({ video: "off", full: false });

test("many questions of one kind are looked through on one page, and each gets its own answer", async ({ browser, request }) => {
  test.setTimeout(150_000);
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Lantern shop", handle: "lantern-shop", visibility: "organization" });
  const cases: [string, string][] = [
    ["Lantern with a crack", "One lantern. Paid 24 euros."],
    ["Lantern without a hook", "One lantern. Paid 31 euros."],
    ["Lantern for a town square", "Sixty lanterns, used for a summer. Paid 4,860 euros."],
    ["Lantern came twice", "Two lanterns. Paid 58 euros."],
    ["Lantern flickers", "One lantern. Paid 35 euros."],
    ["Lantern lost by the post", "One lantern. Paid 28 euros."],
  ];
  const found = new Map<string, string>();
  const mind = new Mind((_turn, messages) => {
    const all = JSON.stringify(messages);
    const id = [...found.keys()].find((k) => all.includes(`ticket:${k}`)) ?? "";
    return { uses: [["finish", { outcome: "done", summary: found.get(id) ?? "Nothing." }]] };
  }, 100);
  const address = await mind.start();
  try {
    await boss.use("providers_connect", { kind: "compatible", name: "Lantern models", address, uses: ["agents"], models: [{ name: "lantern-large", context: 100000, output: 4000, costs: { input: 3, output: 15 } }] });
    await boss.use("agents_save", { text: 'name = "Lantern checker"\nabout = "Finds out what was paid"\nmodel = "lantern-large"\ninstructions = "Say what was paid."\nlimits = { dollars = 1 }\n' });
    const { id: lena, cookies } = await member(browser, "Lena Lantern");
    await asSam(request, "access_give", { place: "team:lantern-shop", to: { member: lena }, level: "manage" });
    const cookie = cookies.map((c) => `${c.name}=${c.value}`).join("; ");
    const as = async (op: string, data: object) => {
      const r = await request.post(`/api/v1/${org}/${op}`, { data, headers: { cookie } });
      expect(r.ok(), `${op}: ${await r.text()}`).toBe(true);
      return (await r.json()).output;
    };
    const text = `name = "Lantern refunds"
on = [{ event = "ticket.labelled", when = "'lantern-refund' in event.about.new_labels" }]
may = { write = ["team:lantern-shop"] }

[[steps]]
id = "check"
name = "Find what was paid"
agent = { agent = "Lantern checker", task = "Look at {{ event.subject }}." }

[[steps]]
id = "agree"
name = "Someone agrees"
ask = { question = "Pay this lantern back?", options = ["Pay it back", "Do not pay"], recommend = "Pay it back" }

[[steps]]
id = "pay"
name = "Pay"
when = "steps.agree.output.answer == 'Pay it back'"
act = { op = "tickets.create", input = { team = "lantern-shop", title = "Pay for {{ event.subject }}" } }
`;
    const { id } = await as("workflows.save", { place: "team:lantern-shop", text });
    await as("workflows.turn_on", { workflow: id });
    const made = new Map<string, string>();
    for (const [title, sum] of cases) {
      const t = await as("tickets.create", { team: "lantern-shop", title });
      found.set(t.id, sum);
      made.set(title, t.id);
    }
    for (const t of made.values()) await as("tickets.update", { ticket: t, labels: ["lantern-refund"] });
    await expect.poll(async () => (await as("runs.list", { workflow: id })).items.filter((r: { state: string }) => r.state === "waiting").length, { timeout: 40_000 }).toBe(cases.length);

    const context = await browser.newContext({ viewport: { width: 1280, height: 700 } });
    await context.addCookies(cookies);
    const page = await context.newPage();
    page.setDefaultTimeout(20_000);
    await open(page, "home");
    // They are one line that says how many, where work waits, and that one of them is unlike the others.
    const row = page.locator(".home-row").filter({ hasText: "Pay this lantern back?" });
    await expect(row).toHaveCount(1);
    await expect(row).toContainText("6 from Lantern refunds");
    await expect(row).toContainText("1 is unlike the others");
    await expect(page.getByRole("list", { name: "Other work waits for this" }).locator(row)).toBeVisible();
    await row.getByRole("link").click();

    const each = page.locator(".each-one");
    await expect(each).toHaveCount(cases.length);
    await expect(each.first()).toContainText("Lantern for a town square");
    await expect(each.first()).toContainText("Far more than the others: 4,860 euros");
    await expect(each.first()).toContainText("used for a summer");
    // No answer is chosen for them.
    await expect(page.locator(".each-one input:checked")).toHaveCount(0);
    const bar = page.getByRole("region", { name: "All of these" });
    await expect(bar).toContainText("0 of 6 chosen");
    await expect(bar.getByRole("button", { name: /^Give/ })).toHaveCount(0);

    // With the keyboard, an answer goes on to the next question.
    await each.first().getByRole("radio", { name: "Do not pay" }).focus();
    await page.keyboard.press("2");
    await expect(each.first().getByRole("radio", { name: "Do not pay" })).toBeChecked();
    await expect(each.nth(1).getByRole("radio", { name: "Pay it back" })).toBeFocused();
    // The rest is answered at once, as far as it was on screen to its end, and can still be changed.
    await each.last().scrollIntoViewIfNeeded();
    for (const one of await each.all()) {
      await one.scrollIntoViewIfNeeded();
      await page.waitForTimeout(800);
    }
    await bar.getByRole("button", { name: "Pay it back for the 5 seen" }).click();
    await expect(bar).toContainText("6 of 6 chosen");
    await each.filter({ hasText: "Lantern flickers" }).getByRole("radio", { name: "Do not pay" }).check();
    // On a phone they open in place of the list, and what was chosen is still chosen.
    await page.setViewportSize({ width: 390, height: 700 });
    await toInbox(page);
    await row.getByRole("link").click();
    await bar.getByRole("button", { name: "Give 6 answers" }).click();
    await expect(page.getByText("Answered: 2 × Do not pay, 4 × Pay it back")).toBeVisible();
    await toInbox(page);
    await expect(row).toHaveCount(0);

    // Only the runs with a yes went on.
    const paid = async () => (await as("tickets.list", { team: "lantern-shop" })).items.map((t: { title: string }) => t.title).filter((t: string) => t.startsWith("Pay for")).sort();
    const yes = cases.map(([title]) => title).filter((t) => t !== "Lantern for a town square" && t !== "Lantern flickers");
    await expect.poll(paid, { timeout: 20_000 }).toEqual(yes.map((t) => `Pay for ticket:${made.get(t)}`).sort());
    await context.close();
  } finally {
    // Nothing of other scripts may be given a model that is gone.
    for (const w of (await boss.use("workflows_list", { place: "team:lantern-shop" })).items) await boss.use("workflows_pause", { workflow: w.id });
    for (const x of (await boss.use("providers_list", {})).items.filter((x: { name: string }) => x.name === "Lantern models")) await boss.use("providers_disconnect", { provider: x.id });
    mind.stop();
  }
});
