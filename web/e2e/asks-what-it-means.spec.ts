// Tickets written in a hurry: the agents ask what they mean before they begin, whoever wrote them answers all on one
// page, and work that rests on a guess says so.
import { expect, test } from "./film";
import { type Line, Mind } from "./mind";
import { member } from "./person";
import { Agent, open } from "./product";

test.use({ video: "off", full: false });

const TICKETS = ["Paint the tiles nicer", "Order more grout as before but less", "Plan the open day"];

test("whoever wrote vague tickets answers all questions on one page, and a guess is named beside the result", async ({ browser, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { handle: "zellige-yard", name: "Zellige yard" });
  const rosa = await member(browser, "Rosa Zellige");
  const milo = await member(browser, "Milo Zellige");
  await boss.use("access_give", { place: "team:zellige-yard", to: { member: rosa.id }, level: "manage" });
  await boss.use("access_give", { place: "team:zellige-yard", to: { member: milo.id }, level: "write" });
  const mind = new Mind((turn, messages): Line => {
    const all = JSON.stringify(messages);
    const title = TICKETS.find((x) => all.includes(x)) ?? "";
    if (turn === 0) return { uses: [["use", { operation: "tickets.context", input: { ticket: /ticket:([a-z0-9]+) was assigned to you/.exec(all)?.[1] ?? "" } }]] };
    if (title && turn === 1) return { uses: [["ask", { question: `What is meant by: ${title}?`, options: [{ label: "The first way", consequence: "I do half of it." }, { label: "The second way", consequence: "I do all of it." }], recommended: 0, looked_up: ["The ticket says no more."] }]] };
    return { uses: [["finish", { outcome: "done", summary: "It is there.", ...(title ? {} : { assumed: ["Only the tiles in the yard count."] }) }]] };
  });
  let provider: { id: string } | undefined;
  try {
    provider = await boss.use("providers_connect", { kind: "compatible", name: "Zellige models", key: "the-model-key", address: await mind.start(), models: [{ name: "zellige-large", context: 100_000, output: 4000, costs: { input: 3, output: 15 } }] });
    const as = async (cookies: typeof rosa.cookies) => {
      const context = await browser.newContext();
      await context.addCookies(cookies);
      return context.newPage();
    };
    const hers = await as(rosa.cookies);
    const his = await as(milo.cookies);
    const api = async (page: typeof his, op: string, data: object) => {
      const r = await page.request.post(`/api/v1/acme/${op}`, { data });
      expect(r.ok(), await r.text()).toBe(true);
      return (await r.json()).output;
    };
    // Milo writes them, and Rosa gives them out.
    for (const [i, title] of [...TICKETS, "Count the tiles"].entries()) {
      const agent = (await boss.use("agents_save", { text: `name = "Zellige helper ${i + 1}"\nabout = "Helps."\nmodel = "zellige-large"\ninstructions = "Help."\ntools = ["tickets.*"]\nmay = { write = ["team:zellige-yard"] }` })).agent.id;
      const ticket = (await api(his, "tickets.create", { team: "zellige-yard", title, unrelated: true })).id;
      await api(hers, "tickets.give", { ticket, agent });
    }

    await open(his, "home");
    await his.getByRole("link", { name: "3 questions about tickets" }).click();
    const each = (title: string) => his.getByRole("article", { name: `What is meant by: ${title}?` });
    await expect(each(TICKETS[0] as string).getByRole("link", { name: TICKETS[0] as string })).toBeVisible();
    await expect(each(TICKETS[0] as string)).toContainText("Recommended. I do half of it.");
    // One gets an answer in his own words, which counts only once there are some.
    const second = each(TICKETS[1] as string);
    await second.getByRole("radio", { name: "Something else" }).check();
    await expect(his.getByRole("status").filter({ hasText: "of 3 chosen" })).toHaveText("0 of 3 chosen");
    await second.getByLabel("Your answer, or a question back").fill("Half as much as last time");
    await each(TICKETS[2] as string).getByRole("radio", { name: /^The second way/ }).check();
    await each(TICKETS[0] as string).getByRole("radio", { name: /^The first way/ }).check();
    await his.setViewportSize({ width: 320, height: 700 });
    expect(await his.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    await his.getByRole("button", { name: "Give 3 answers" }).click();
    await expect(his.getByText("3 questions answered")).toBeVisible();

    // Each goes on with its answer. Rosa was asked nothing, and sees which one rests on a guess.
    await open(hers, "home");
    await hers.getByRole("link", { name: "4 agents say that 4 tickets are done" }).click();
    const counted = hers.getByRole("article", { name: "Count the tiles" });
    await expect(counted).toContainText("It rests on a guess");
    await expect(counted).toContainText("Only the tiles in the yard count.");
    await expect(hers.getByText("It rests on a guess")).toHaveCount(1);
  } finally {
    if (provider) await boss.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});
