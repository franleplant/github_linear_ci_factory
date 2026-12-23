import { expect, look, say, test } from "./film";
import { Mind } from "./mind";
import { Keys, mail, signUp } from "./person";
import { Agent, open, org } from "./product";

const filming = process.env.RECORD === "1";
const reports = ["Login fails", "Export is empty", "Search is slow", "Photo is upside down", "Total is wrong", "Mail arrives twice", "Menu is cut off", "Page is blank", "Link is dead", "Sound is off", "Date is wrong", "Price is missing"];

test("a person has two versions of an agent do the same past tasks, and learns which is better", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  // The version that was told to ask does the whole task. The other one leaves some out.
  const mind = new Mind(
    (turn, messages) => {
      const all = JSON.stringify(messages);
      const n = reports.findIndex((r) => all.includes(`report: ${r}`));
      const asks = all.includes("Ask for what is missing");
      if (turn === 0) return { uses: [["use", { operation: "tickets.create", input: { team: "care", title: `Look into: ${reports[n]}` } }]] };
      if (asks || n % 6 === 5) return { uses: [["finish", { outcome: "done", summary: `I opened a ticket for "${reports[n]}" and asked in it for what is missing.` }]] };
      return { uses: [["finish", { outcome: "partly", summary: `I opened a ticket for "${reports[n]}".`, not_done: ["Finding out which browser it was"] }]] };
    },
    filming ? 250 : 10,
  );
  let provider: { id: string } | undefined;
  try {
    await owner.use("access_create_team", { handle: "care", name: "Customer care" });
    const costs = { input: 3, output: 15 };
    provider = await owner.use("providers_connect", { kind: "compatible", name: "Models for care", address: await mind.start(), models: [{ name: "care-large", context: 100_000, output: 4000, costs }] });
    const text = (how: string) => `name = "Carer"\nabout = "Looks into reports"\nmodel = "care-large"\ninstructions = "${how}"\ntools = ["tickets.*"]\nmay = { write = ["team:care"] }\nlimits = { dollars = 1 }`;
    const { agent } = await owner.use("agents_save", { text: text("Open a ticket for each report.") });
    for (const r of reports) await owner.use("agents_assign", { agent: agent.id, task: `Look into this report: ${r}`, place: "team:care" });
    const working = async () => (await owner.use("runs_list", { place: "team:care", open: true })).items.length;
    await expect.poll(working, { timeout: 60_000 }).toBe(0);
    await owner.use("agents_save", { agent: agent.id, text: text("Open a ticket for each report. Ask for what is missing.") });
    const tickets = async () => (await owner.use("tickets_list", { team: "care" })).items.length;
    expect(await tickets()).toBe(reports.length);

    await Keys.on(page);
    await owner.use("access_invite", { email: "lena@example.com", role: "admin", place: "team:care", level: "manage" });
    await page.goto(/http\S+\/join\/\S+/.exec((await mail("lena@example.com", /invited you/)).body)?.[0] ?? "");
    await say(page, "Lena looks after customer care. She joins with an account of her own.");
    await signUp(page, "Lena", "lena@example.com");
    await page.getByRole("button", { name: `Join ${org}` }).click();
    await expect(page.getByRole("navigation", { name: "Main screens" }).first()).toBeVisible();
    await open(page, `agents/a/${agent.id}`);
    await say(page, "The agent Carer has new instructions. Is it better now? Lena does not have to guess.");
    await page.getByRole("button", { name: "Compare versions" }).click();
    const form = page.getByRole("dialog");
    await expect(form.getByLabel("This version")).toHaveValue("1");
    await expect(form.getByLabel("With this one")).toHaveValue("2");
    await say(page, "Both versions do its latest tasks again. They only rehearse, so nothing is kept.");
    await form.getByRole("button", { name: "Compare", exact: true }).click();

    await expect(page.getByRole("heading", { name: "Version 1 and version 2" })).toBeVisible();
    await expect(page.getByText("12 tasks count, because both finished them.")).toBeVisible({ timeout: 60_000 });
    const table = page.getByRole("region", { name: "Which is better" });
    await expect(table.getByText("Version 2 did better.")).toBeVisible();
    await expect(table.getByText("No clear difference. Chance could explain this one.").first()).toBeVisible();
    await say(page, "On 10 of 12 tasks the new version did better, and never worse. That is enough to say so.");
    await page.screenshot({ path: "../evidence-out/versions.png", fullPage: true });
    // Nothing they did was kept.
    expect(await tickets()).toBe(reports.length);

    const first = page.locator("ol.compared > li").first();
    await first.scrollIntoViewIfNeeded();
    await expect(first.getByRole("link", { name: /^Look into this report: / })).toBeVisible();
    await expect(first.getByText("Finding out which browser it was")).toBeVisible();
    await look(page);
    await say(page, "That is what the agents say of themselves. Lena reads what they did, and disagrees on some.");
    for (let n = 0; n < 3; n++) {
      const task = page.locator("ol.compared > li").nth(n);
      await task.getByRole("button", { name: "Version 1 did it better" }).click();
      await expect(task.getByText("Lena")).toBeVisible();
    }
    await expect(table.getByText("Version 2 did better.")).toBeHidden();
    await table.scrollIntoViewIfNeeded();
    await say(page, "What a person says counts. Now it is no longer clear, and Plumbline says that too.");
  } finally {
    // Agents of other scripts must not ask a model that is gone.
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});
