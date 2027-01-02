import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { member } from "./person";
import { Agent, open } from "./product";

test.use({ full: false });

const WHY: Record<string, string> = { "Wick trimmer": "The tide table did not load.", "Lens polisher": "I could not open the tide table. It answers 503.", "Bell ringer": "Tide table unavailable." };

test("a model that refuses its key holds work up, and what several agents could not do is one line", { tag: "@film" }, async ({ page, request, browser }) => {
  const owner = Agent.owner(request);
  let fails = false;
  // Each time that they begin they hold their tickets anew.
  let epoch = 1;
  const mind = new Mind((turn, messages): Line => {
    const told = JSON.stringify(messages);
    const ticket = /ticket:([a-z0-9]+) was assigned to you/.exec(told)?.[1] ?? "";
    if (fails) return { uses: [["finish", { outcome: "failed", summary: WHY[Object.keys(WHY).find((n) => told.includes(`You are ${n}`)) ?? ""] }]] };
    const lines: Line[] = [{ uses: [["use", { operation: "tickets.claim", input: { ticket } }]] }, { uses: [["use", { operation: "tickets.finish", input: { ticket, epoch } }]] }];
    return lines[turn] ?? { uses: [["finish", { outcome: "done", summary: "It is done." }]] };
  }, 10);
  let provider: { id: string } | undefined;
  try {
    await owner.use("access_create_team", { handle: "lamp-house", name: "Lamp house" });
    const settings = { kind: "compatible", name: "Models for the lamp house", address: await mind.start(), models: [{ name: "lamp-large", context: 100_000, output: 4000 }] };
    provider = await owner.use("providers_connect", settings);
    const ines = await member(browser, "Ines Faro");
    await owner.use("access_give", { place: "team:lamp-house", to: { member: ines.id }, level: "manage" });
    const agents: string[] = [];
    for (const name of Object.keys(WHY)) agents.push((await owner.use("agents_save", { text: `name = "${name}"\nmodel = "lamp-large"\ninstructions = "You are ${name}."\ntools = ["tickets.*"]\nmay = { write = ["team:lamp-house"] }` })).agent.id);
    await page.context().addCookies(ines.cookies);
    await open(page, "home");
    const give = async (what: string): Promise<string[]> => {
      const to = [];
      for (const agent of agents) for (const _ of [1, 2]) to.push({ agent, ticket: (await owner.use("tickets_create", { team: "lamp-house", title: `${what} ${to.length + 1}`, unrelated: true })).id as string });
      const answer = await page.request.post("/api/v1/acme/tickets.give_out", { data: { to } });
      expect(answer.ok(), await answer.text()).toBe(true);
      return to.map((x) => x.ticket);
    };
    const done = async (tickets: string[]) => {
      for (const ticket of tickets) await expect.poll(async () => (await owner.use("tickets_get", { ticket })).ticket.category, { timeout: 60_000 }).toBe("done");
    };

    mind.refuses = true;
    const first = await give("Watch");
    const line = page.getByRole("link", { name: /6 tasks wait: Models for the lamp house does not answer/ });
    await expect(line).toBeVisible({ timeout: 30_000 });
    await say(page, "The key of a model was revoked. Six tickets wait for it, and Ines has one line.");
    await line.click();
    await expect(page.getByText("This key was revoked.").first()).toBeVisible();
    await expect(page.getByText("Those who manage the organization were told")).toBeVisible();
    await look(page);
    mind.refuses = false;
    await owner.use("providers_connect", { ...settings, provider: provider!.id, key: "a-new-key-for-the-lamps" });
    await done(first);
    await open(page, "home");
    await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
    await expect(line).toBeHidden();
    await say(page, "With a new key everything went on by itself, and the line is gone.");

    fails = true;
    const second = await give("Tide");
    const stopped = page.getByRole("link", { name: "3 agents stopped before 6 tickets were finished" });
    await expect(stopped).toBeVisible({ timeout: 30_000 });
    await stopped.click();
    for (const why of Object.values(WHY)) await expect(page.getByText(why).first()).toBeVisible();
    await say(page, "This time they stopped for a reason of their own. Each says it in its words, and it is easy to see that it is one.");
    await look(page);
    fails = false;
    epoch = 2;
    // Each reason has room for its own answer, and only whoever stopped for it reads that.
    const table = page.getByRole("group", { name: WHY["Lens polisher"]! });
    await expect(table).toContainText("2 tickets");
    await table.getByRole("textbox", { name: "What is different now" }).fill("The tide table is up again.");
    // Those without an answer would only stop again, so they are left out until they have one.
    await page.getByRole("button", { name: "Give 2 tickets again" }).click();
    await done(second.slice(2, 4));
    for (const who of ["Wick trimmer", "Bell ringer"]) {
      await open(page, "home");
      await page.getByRole("link", { name: `${who} stopped before 2 tickets were finished` }).click();
      await expect(page.getByRole("group", { name: WHY[who]! })).toBeVisible();
      await page.getByRole("button", { name: "Give all of them again" }).click();
    }
    await done(second);
    await say(page, "Each gets its tickets back with what is different now, and all of it is done.");
  } finally {
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});
