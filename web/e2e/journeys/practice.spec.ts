// The demo of scripts/demo.py: the same team, put into this Plumbline by the same program, with the
// practice model behind its agents. It also shows how a key is entered, and what a wrong one looks like.
import { type ChildProcess, execFileSync, spawn } from "node:child_process";
import { resolve } from "node:path";
import { expect, say, test } from "../film";
import { Agent, open, org, signIn } from "../product";
import { Runner, filming } from "./workshop";

const top = resolve(import.meta.dirname, "../../..");
const KEY = "a-key-for-practice";
const REPORT = "When I add the same tea twice, the page asks me to pay for one only.";

/** The practice model as its own program, and where it answers. */
async function practice(key = ""): Promise<{ program: ChildProcess; address: string }> {
  const args = ["serve", "--listen", "127.0.0.1:0", "--thinks", filming ? "2500" : "50"];
  const program = spawn(`${process.env.BUILT}/practice`, args, { env: { ...process.env, PRACTICE_KEY: key }, stdio: ["ignore", "pipe", "inherit"] });
  const address = await new Promise<string>((found, failed) => {
    program.stdout?.once("data", (d: Buffer) => found(/http:\/\/[\d.:]+\d/.exec(d.toString())?.[0] ?? ""));
    program.once("exit", () => failed(new Error("The practice model did not start.")));
  });
  return { program, address: `${address}/v1` };
}

// It would find the same team there already.
test.skip(Boolean(process.env.MODEL_KEY), "real-model.spec.ts puts the demo there when there is a key");

test("the demo works without a key, and says at once whether a key is right", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  const [free, locked] = [await practice(), await practice(KEY)];
  const args = ["scripts/demo.py", "fill", "--url", process.env.E2E_URL ?? "", "--org", org, "--token", boss.token, "--practice", free.address];
  const made = JSON.parse(execFileSync("python3", args, { cwd: top, encoding: "utf8" }).trim().split("\n").at(-1) ?? "") as { repo: string; channel: string; provider: string; agents: Record<string, string> };
  const runner = await Runner.start(boss, "org");
  const connected = [made.provider];
  // Another journey may have a Builder already, and then this one is called Builder 2.
  const named = (name: string) => {
    const found = Object.entries(made.agents).find(([n]) => n.replace(/ \d+$/, "") === name)?.[1];
    if (!found) throw new Error(`The demo has no ${name}, only ${Object.keys(made.agents).join(", ")}`);
    return found;
  };
  try {
    await signIn(page);
    await open(page, "agents/models");
    const first = page.getByRole("region", { name: /Practice model/ });
    await expect(first).toContainText("Works");
    await say(page, "The agents of this demo think with a practice model. It needs no key, and has prepared answers for a few tasks.");

    await say(page, "A real model needs a key. Sam enters one here, and gets it wrong. In this film, a second practice model stands in for the real one.");
    await page.getByRole("button", { name: "Connect another model" }).click();
    const form = page.getByRole("dialog");
    await form.getByLabel("What to call it").fill("Real model");
    await form.getByLabel("Address").fill(locked.address);
    await form.getByLabel("API key").fill("a-wrong-key");
    await form.getByLabel("Model, as the service calls it").fill("practice");
    await form.getByRole("button", { name: "Connect" }).click();
    const real = page.getByRole("region", { name: "Provider Real model" });
    await expect(real).toContainText("It does not accept the key");
    connected.push((await boss.use("providers_list", {})).items.find((x: { name: string }) => x.name === "Real model").id);
    await say(page, "It is tried right away, so a wrong key shows here, and not later in an agent's work.");
    await page.screenshot({ path: "../evidence-out/wrong-key.png" });
    await real.getByRole("button", { name: "Edit" }).click();
    await form.getByLabel("API key").fill(KEY);
    await form.getByRole("button", { name: "Save" }).click();
    await expect(real).toContainText("Works");
    await expect(real).not.toContainText("It does not accept the key");
    await say(page, "With the right key, it works. Nobody can read the key back.");
    expect(await page.content()).not.toContain(KEY);
    await page.screenshot({ path: "../evidence-out/right-key.png" });

    await open(page, `chat/c/${made.channel}`);
    await say(page, "Now a bug. Sam tells an agent, Mechanic, in a channel.");
    const box = page.getByRole("textbox", { name: "Write to shop-bugs" });
    await box.pressSequentially("@Mechanic");
    await page.getByRole("option", { name: /Mechanic/ }).first().click();
    await box.pressSequentially(` ${REPORT}`);
    await page.keyboard.press("Enter");
    const message = page.locator(".message", { hasText: REPORT }).first();
    await message.getByRole("link", { name: /repl(y|ies)/ }).click({ timeout: 60_000 });
    const thread = page.getByRole("region", { name: "Thread" });
    await expect(thread).toContainText("am working on it", { timeout: 60_000 });
    await say(page, "The answers are prepared, but the work is real. It made a ticket, and now it changes code and runs the tests in a container.");
    await expect(thread).toContainText("The sum left out how many there are of each tea", { timeout: 240_000 });
    await say(page, "It repaired the bug. A test failed before, and passes now.");

    const { items: [listed] } = await boss.use("pulls_list", { repo: made.repo });
    const pull = listed.pull.id as number;
    await open(page, `pulls/${pull}`);
    await expect(page.getByRole("heading", { name: "Count every tea in the sum" })).toBeVisible();
    await expect(page.getByRole("listitem").filter({ hasText: "Two of the same tea cost twice as much as one." }).filter({ hasText: "Tested" }).first()).toBeVisible({ timeout: 120_000 });
    await say(page, "What the ticket asked for has a test behind it. Merging is left to a person.");
    await page.getByRole("link", { name: "Conversation" }).first().click();
    // What agents say is folded, below what people say.
    await page.locator("summary").filter({ hasText: "Reviewer" }).click({ timeout: 240_000 });
    const remark = page.getByText("I found nothing wrong. Three green teas and two black ones").first();
    await expect(remark).toBeVisible();
    await remark.evaluate((e) => e.scrollIntoView({ block: "center" }));
    await say(page, "Another agent, Reviewer, looked at the change by itself and tried other numbers of teas.");

    // The other prepared tasks, without the screen, so not in a film.
    if (filming) return;
    const { items } = await boss.use("tickets_list", { team: "tea" });
    const idOf = (title: string) => items.find((t: { title: string }) => t.title === title).id as string;
    await boss.use("tickets_update", { ticket: idOf("Say how many teas are in the cart"), assignee: named("Builder") });
    await boss.use("tickets_update", { ticket: idOf("Let customers pay by card"), assignee: named("Builder") });
    const goal = await boss.use("proposals_ask", { team: "tea", goal: "Customers can order a gift.", writer: named("Planner") });
    await expect.poll(async () => (await boss.use("proposals_get", { proposal: goal.id })).changes.length, { timeout: 60_000 }).toBe(5);
    const pulls = async () => (await boss.use("pulls_list", { repo: made.repo })).items.map((x: { pull: { title: string } }) => x.pull.title);
    await expect.poll(pulls, { timeout: 240_000 }).toContain("Say how many teas are in the cart");
    // It has nothing for the other ticket, and says so instead of pretending.
    const ended = async () => {
      const { items: runs } = await boss.use("runs_list", { place: "team:tea" });
      return JSON.stringify(await Promise.all(runs.map((r: { id: string }) => boss.use("runs_get", { run: r.id }))));
    };
    await expect.poll(ended, { timeout: 60_000 }).toContain("have none for this ticket");
  } finally {
    runner.stop();
    for (const provider of connected) await boss.use("providers_disconnect", { provider }).catch(() => undefined);
    for (const m of [free, locked]) m.program.kill();
  }
});
