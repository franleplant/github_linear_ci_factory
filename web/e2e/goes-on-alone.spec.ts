import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { member } from "./person";
import { Agent, open } from "./product";

test.use({ full: false });

const WORK = ["Glaze the bowls", "Fire the kiln", "Mix the slip", "Stack the shelves", "Weigh the clay", "Label the jars"];

test("one person lets two agents go on until the morning, and sees what came of it", { tag: "@film" }, async ({ page, request, browser }) => {
  const owner = Agent.owner(request);
  const mind = new Mind((turn, messages): Line => {
    const all = JSON.stringify(messages);
    const ticket = /ticket:([a-z0-9]+) was assigned to you/.exec(all)?.[1] ?? "";
    if (turn === 0) return { uses: [["use", { operation: "tickets.context", input: { ticket } }]] };
    if (all.includes("You cannot reach the kiln.")) return { uses: [["finish", { outcome: "failed", summary: "The kiln does not answer.", not_done: ["All of it."] }]] };
    return { uses: [["finish", { outcome: "done", summary: "It is done." }]] };
  }, 100);
  let provider: { id: string } | undefined;
  try {
    await owner.use("access_create_team", { handle: "stoneware-yard", name: "Stoneware yard" });
    provider = await owner.use("providers_connect", { kind: "compatible", name: "Models for the stoneware yard", address: await mind.start(), models: [{ name: "stoneware-large", context: 200_000, output: 4000, costs: { input: 3, output: 15 } }] });
    const nils = await member(browser, "Nils Potter");
    await owner.use("access_give", { place: "team:stoneware-yard", to: { member: nils.id }, level: "manage" });
    for (const [name, can] of [["Stoneware one", "You do all of it."], ["Stoneware two", "You cannot reach the kiln."]]) {
      const text = `name = "${name}"\nmodel = "stoneware-large"\ninstructions = "${can}"\ntools = ["tickets.*"]\nmay = { write = ["team:stoneware-yard"] }`;
      const agent = (await owner.use("agents_save", { text })).agent.id as string;
      await owner.use("access_set_sponsor", { agent, sponsor: { member: nils.id } });
    }
    for (const title of WORK) await owner.use("tickets_create", { team: "stoneware-yard", title, unrelated: true });

    await page.context().addCookies(nils.cookies);
    await open(page, "agents");
    const free = page.getByRole("list", { name: "Free for work" }).getByRole("listitem").filter({ hasText: "Stoneware yard" });
    await expect(free.getByText("6 tickets are ready, and nobody took them")).toBeVisible();
    await say(page, "Two agents have nothing to do, and six tickets are ready.");
    await look(page);
    await free.getByRole("button", { name: "Give out tickets" }).click();
    const dialog = page.getByRole("dialog", { name: "Give out tickets" });
    await dialog.getByRole("checkbox", { name: "Then go on with the next ones" }).check();
    await expect(dialog.getByLabel("Until")).toHaveValue(/T08:00$/);
    await say(page, "One more tick, and each agent takes the next ticket by itself until eight in the morning.");
    await look(page);
    await dialog.getByRole("button", { name: "Give out", exact: true }).click();

    const next = page.getByRole("list", { name: "What comes next" }).getByRole("listitem").filter({ hasText: "Stoneware yard" });
    await expect(next.getByText("Go on by themselves until")).toBeVisible();
    await expect(next.getByText("6 taken · 4 done · 2 given up · 1 agent gave up two in a row and takes no more")).toBeVisible({ timeout: 60_000 });
    await expect(free.getByText("2 tickets are left, which agents stopped at")).toBeVisible();
    await say(page, "Nobody was there. Four are done, and the agent that gave up twice takes no more.");
    await look(page);
    await next.getByRole("button", { name: "Stop" }).click();
    await expect(next.getByText("Went on by themselves, which is over")).toBeVisible();

    // Someone else let one of them go on, which nobody ends without seeing it.
    const olga = await member(browser, "Olga Potter");
    await owner.use("access_give", { place: "team:stoneware-yard", to: { member: olga.id }, level: "manage" });
    const hers = await browser.newContext({ baseURL: process.env.E2E_URL! });
    await hers.addCookies(olga.cookies);
    const now = (await (await hers.request.post("/api/v1/acme/tickets.free_agents", { data: {} })).json()).output;
    const agents = now.keep_on.find((x: { team: string }) => x.team === "stoneware-yard").agents.map((a: { agent: string }) => a.agent);
    const set = await hers.request.post("/api/v1/acme/tickets.keep_on", { data: { team: "stoneware-yard", agents, until: Date.now() + 3_600_000 } });
    expect(set.ok(), await set.text()).toBe(true);
    await page.reload();
    await free.getByRole("button", { name: "Give out tickets" }).click();
    await dialog.getByRole("checkbox", { name: "Then go on with the next ones" }).check();
    const take = dialog.getByRole("checkbox", { name: "Also take 2 agents that already go on for someone" });
    await expect(dialog.getByText("Olga Potter")).toBeVisible();
    await take.check();
    await say(page, "Olga let the same agents go on. That is said before, and she is told. The two tickets that are ticked get another try.");
    await look(page);
    await dialog.getByRole("button", { name: "Give out", exact: true }).click();
    await expect(page.getByText("They go on by themselves now")).toBeVisible();
    const told = async () => (await hers.request.post("/api/v1/acme/inbox.list", { data: {} })).text();
    await expect.poll(told).toContain("They let 2 agents go on in their own name");
    await hers.close();

    await open(page, "");
    await expect(page.getByRole("list", { name: "Look at this first" }).getByText("5 tickets are done")).toBeVisible({ timeout: 30_000 });
    await say(page, "In the inbox, all that is done is one line.");
    await look(page);
  } finally {
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});
