import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { member } from "./person";
import { Agent, open } from "./product";

test.use({ full: false });

test("whoever answers for someone also decides what their agents need", { tag: "@film" }, async ({ page, request, browser }) => {
  const owner = Agent.owner(request);
  const mind = new Mind((turn, messages): Line => {
    const ticket = /ticket:([a-z0-9]+) was assigned to you/.exec(JSON.stringify(messages))?.[1] ?? "";
    if (turn === 0) return { uses: [["use", { operation: "tickets.claim", input: { ticket } }]] };
    if (turn === 1) return { uses: [["plan", { milestones: [{ text: "File the keys", done: true }, { text: "Try them", done: false }] }]] };
    // More than it can pay for at first, and less than with as much again.
    if (turn < 33) return { thought: "The keys are filed. I try them one by one.", uses: [["use", { operation: "tickets.get", input: { ticket } }]] };
    if (turn === 33) return { uses: [["use", { operation: "tickets.finish", input: { ticket, epoch: 1 } }]] };
    return { uses: [["finish", { outcome: "done", summary: "The keys turn." }]] };
  }, 10);
  let provider: { id: string } | undefined;
  try {
    await owner.use("access_create_team", { handle: "lock-yard", name: "Lock yard" });
    provider = await owner.use("providers_connect", { kind: "compatible", name: "Models for the lock yard", address: await mind.start(), models: [{ name: "lock-large", context: 100_000, output: 4000, costs: { input: 1, output: 200 } }] });
    const [vera, noor] = [await member(browser, "Vera Moss"), await member(browser, "Noor Dahl")];
    for (const { id } of [vera, noor]) await owner.use("access_give", { place: "team:lock-yard", to: { member: id }, level: "write" });

    await page.context().addCookies(vera.cookies);
    await open(page, "inbox/settings");
    await page.getByRole("button", { name: "Choose who answers" }).click();
    await page.getByRole("combobox", { name: "Who answers" }).selectOption({ label: "Noor Dahl" });
    await page.getByRole("button", { name: "Let them answer" }).click();
    await expect(page.getByText(/Noor Dahl answers your questions, and decides what your agents need/)).toBeVisible();
    await say(page, "Vera answers for two agents and goes away. Noor answers for Vera until she is back.");
    await look(page);

    const to: { agent: string; ticket: string }[] = [];
    for (const name of ["Key filer", "Lock fitter"]) {
      const agent = (await owner.use("agents_save", { text: `name = "${name}"\nmodel = "lock-large"\ninstructions = "You are ${name}."\ntools = ["tickets.*"]\nmay = { write = ["team:lock-yard"] }\nlimits = { dollars = 1 }` })).agent.id as string;
      await owner.use("access_set_sponsor", { agent, sponsor: { member: vera.id } });
      to.push({ agent, ticket: (await owner.use("tickets_create", { team: "lock-yard", title: `Keys for ${name}`, unrelated: true })).id as string });
    }
    await owner.use("tickets_give_out", { to });

    await page.context().addCookies(noor.cookies);
    await open(page, "home");
    const line = page.getByRole("link", { name: "2 tasks cost all that they may" });
    await expect(line).toBeVisible({ timeout: 60_000 });
    await line.click();
    await expect(page.getByText(/You decide this for Vera Moss\./)).toBeVisible();
    await say(page, "Both agents spent all that a task may cost. Noor is asked, and sees for whom.");
    await look(page);
    await page.getByRole("button", { name: "Give each $1.00 more" }).click();
    for (const { ticket } of to) await expect.poll(async () => (await owner.use("tickets_get", { ticket })).ticket.category, { timeout: 60_000 }).toBe("done");

    await page.context().addCookies(vera.cookies);
    await open(page, "home");
    await expect(page.getByRole("link", { name: /cost all that/ })).toHaveCount(0);
    await open(page, "home/away");
    const decided = page.getByRole("list", { name: "Decided without you" });
    await expect(decided.getByRole("listitem").filter({ hasText: "It was given more to spend on this." })).toHaveCount(2);
    await expect(decided.getByText("Noor Dahl").first()).toBeVisible();
    await say(page, "When Vera is back, the work is done, and she reads who decided what.");
    await look(page);
  } finally {
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});
