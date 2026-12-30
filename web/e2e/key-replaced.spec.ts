import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { member } from "./person";
import { Agent, open } from "./product";
import { Service } from "./service";

test.use({ full: false });

const NAMES = ["Loom watcher", "Shuttle winder", "Selvedge checker"];

test("a key that is replaced while agents need it stops none of them, even if it is mistyped", { tag: "@film" }, async ({ page, request, browser }) => {
  const owner = Agent.owner(request);
  const good = ["the-old-loom-key", "the-new-loom-key"];
  const sentry = new Service(() => ({ id: "7", title: "The thread broke", culprit: "loom/warp" }));
  sentry.status = (key) => (good.some((g) => key.endsWith(g)) ? 200 : 401);
  const mind = new Mind((turn, messages): Line => {
    const ticket = /ticket:([a-z0-9]+) was assigned to you/.exec(JSON.stringify(messages))?.[1] ?? "";
    const lines: Line[] = [
      { uses: [["use", { operation: "tickets.claim", input: { ticket } }]] },
      { uses: [["use", { operation: "@loom-errors.get_issue", input: { organization: "weavers", issue: "7" } }]] },
    ];
    return lines[turn] ?? { uses: [["finish", { outcome: "done", summary: JSON.stringify(messages).includes("The thread broke") ? "The thread broke." : "I could not read it." }]] };
  }, 10);
  let provider: { id: string } | undefined;
  try {
    await owner.use("access_create_team", { handle: "weaving-shed", name: "Weaving shed" });
    provider = await owner.use("providers_connect", { kind: "compatible", name: "Models for the weaving shed", address: await mind.start(), models: [{ name: "loom-large", context: 100_000, output: 4000 }] });
    await owner.use("connections_connect", { service: "sentry", id: "loom-errors", name: "Loom errors", key: "the-old-loom-key", private: true, inside: true, address: await sentry.start() });
    const ida = await member(browser, "Ida Webber");
    await owner.use("access_give", { place: "connection:loom-errors", to: { member: ida.id }, level: "manage" });
    const agents: string[] = [];
    for (const name of NAMES) {
      const made = await owner.use("agents_save", { text: `name = "${name}"\nmodel = "loom-large"\ninstructions = "Help."\ntools = ["tickets.*", "@loom-errors.*"]\nmay = { write = ["team:weaving-shed"], read = ["connection:loom-errors"] }` });
      await owner.use("access_give", { place: "connection:loom-errors", to: { member: made.agent.id }, level: "read" });
      agents.push(made.agent.id);
    }
    await page.context().addCookies(ida.cookies);
    const enter = async (button: string, key: string) => {
      await page.getByRole("button", { name: button }).click();
      const form = page.getByRole("dialog");
      await form.getByLabel("Key", { exact: true }).fill(key);
      await look(page);
      await form.getByRole("button", { name: "Save" }).click();
      await expect(form).toBeHidden();
    };

    await open(page, "agents/connections/loom-errors");
    const about = page.locator("details", { has: page.getByRole("heading", { name: "Key", exact: true }) });
    await expect(about).toContainText("3 agents need it");
    await about.locator("summary").click();
    for (const name of NAMES) await expect(about.getByText(name)).toBeVisible();
    await say(page, "Ida looks after a service that three agents need. Its page says which ones.");
    await enter("Replace the key", "the-new-loom-kex");
    await expect(about).toContainText("The new one was not used yet");
    await say(page, "She replaces the key, but mistypes the new one. The one before stays until the new one works.");

    const to = [];
    for (const [n, agent] of agents.entries()) to.push({ agent, ticket: (await owner.use("tickets_create", { team: "weaving-shed", title: `Look at error 7, part ${n + 1}`, unrelated: true })).id });
    await owner.use("tickets_give_out", { to });
    const outcomes = async () => ((await owner.use("runs_list", { place: "team:weaving-shed" })).items as { state: string }[]).map((r) => r.state);
    await expect.poll(outcomes, { timeout: 60_000 }).toEqual(["succeeded", "succeeded", "succeeded"]);
    expect(JSON.stringify(mind.heard)).toContain("The thread broke");

    await open(page, "home");
    const line = page.getByRole("link", { name: /Loom errors refused its new key/ });
    await expect(line).toBeVisible({ timeout: 30_000 });
    await say(page, "The service refused it. All three agents finished their work with the key before, and Ida has one line.");
    await line.click();
    await expect(page.getByText("Nothing stopped: the one before is used again.")).toBeVisible();
    await enter("Enter a new key", "the-new-loom-key");
    await open(page, "home");
    await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
    await expect(line).toBeHidden();

    // A day before its end, as she says it.
    const day = new Date(Date.now() + 36 * 3_600_000);
    const date = [day.getFullYear(), String(day.getMonth() + 1).padStart(2, "0"), String(day.getDate()).padStart(2, "0")].join("-");
    await open(page, "agents/connections/loom-errors");
    await about.locator("summary").click();
    await page.getByRole("button", { name: "Say when it runs out" }).click();
    await page.getByRole("dialog").getByLabel("Runs out on").fill(date);
    await page.getByRole("dialog").getByRole("button", { name: "Save" }).click();
    await expect(page.getByRole("dialog")).toBeHidden();
    await expect(about).toContainText("Runs out");
    await open(page, "home");
    await expect(page.getByRole("link", { name: /The key of Loom errors runs out/ })).toBeVisible();
    await say(page, "Before a key ends, she hears of it, and how many agents need it.");
  } finally {
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    mind.stop();
    sentry.stop();
  }
});
