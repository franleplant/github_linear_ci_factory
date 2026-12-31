// An answer given in a hurry was wrong, and the work is already done with it: whoever changes it on the ticket sends
// the work back in the same step. If they do not, whoever looks at the work sees that the answer is another one now.
import { expect, test } from "./film";
import { type Line, Mind } from "./mind";
import { member } from "./person";
import { Agent, open } from "./product";

test.use({ video: "off", full: false });

const TICKETS = ["Order boxes for the gypsum", "Order bags for the gypsum"];

test("whoever changes an answer sends back what was done with the old one, or it is marked", async ({ browser, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { handle: "gypsum-yard", name: "Gypsum yard" });
  const rosa = await member(browser, "Rosa Gypsum");
  const milo = await member(browser, "Milo Gypsum");
  await boss.use("access_give", { place: "team:gypsum-yard", to: { member: rosa.id }, level: "manage" });
  await boss.use("access_give", { place: "team:gypsum-yard", to: { member: milo.id }, level: "write" });
  const mind = new Mind((turn, messages): Line => {
    const all = JSON.stringify(messages);
    if (turn === 0) return { uses: [["use", { operation: "tickets.context", input: { ticket: /ticket:([a-z0-9]+) was assigned to you/.exec(all)?.[1] ?? "" } }]] };
    if (turn === 1 && !all.includes("Decided:")) return { uses: [["ask", { question: `How large for: ${TICKETS.find((x) => all.includes(x))}?`, options: [{ label: "20 cm", consequence: "As before." }, { label: "24 cm", consequence: "A bit more." }], recommended: 0, looked_up: ["The ticket says no more."] }]] };
    return { uses: [["finish", { outcome: "done", summary: "They are ordered." }]] };
  });
  let provider: { id: string } | undefined;
  try {
    provider = await boss.use("providers_connect", { kind: "compatible", name: "Gypsum models", key: "the-model-key", address: await mind.start(), models: [{ name: "gypsum-large", context: 100_000, output: 4000, costs: { input: 3, output: 15 } }] });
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
    const ids: string[] = [];
    for (const [i, title] of TICKETS.entries()) {
      const agent = (await boss.use("agents_save", { text: `name = "Gypsum helper ${i + 1}"\nabout = "Helps."\nmodel = "gypsum-large"\ninstructions = "Help."\ntools = ["tickets.*"]\nmay = { write = ["team:gypsum-yard"] }` })).agent.id;
      const ticket = (await api(his, "tickets.create", { team: "gypsum-yard", title, unrelated: true })).id;
      ids.push(ticket);
      await api(hers, "tickets.give", { ticket, agent });
      const asked = async () => (await api(his, "decisions.list", { about: `ticket:${ticket}` })).items[0]?.decision.id;
      await expect.poll(asked).toBeTruthy();
      await api(his, "decisions.answer", { decision: await asked(), option: 0 });
      await expect.poll(async () => (await api(his, "tickets.get", { ticket })).ticket.category).toBe("in_review");
    }

    // Milo changes the answer on each ticket. The first goes back at once.
    const change = async (ticket: string) => {
      await open(his, `tickets/t/${ticket}`);
      await his.getByText("How it came to this").click();
      await his.getByRole("button", { name: "Change the answer" }).click();
      const form = his.getByRole("dialog", { name: "Change the answer" });
      await form.getByRole("radio", { name: "24 cm" }).check();
      return form;
    };
    const first = await change(ids[0] as string);
    const back = first.getByRole("checkbox", { name: `Send “${TICKETS[0]}” back to Gypsum helper 1` });
    await expect(back).toBeChecked();
    await his.setViewportSize({ width: 320, height: 700 });
    expect(await his.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    await his.setViewportSize({ width: 1280, height: 720 });
    await first.getByRole("button", { name: "Change the answer" }).click();
    // Why it came back names the question, for whoever may read it.
    await expect(his.locator(".notice", { hasText: "Why it came back" })).toContainText(`How large for: ${TICKETS[0]}?`);
    await expect.poll(async () => (await api(his, "tickets.get", { ticket: ids[0] })).ticket.hold?.epoch).toBe(2);

    // The second stays with Rosa, who is told by the work itself.
    const second = await change(ids[1] as string);
    await second.getByRole("checkbox", { name: `Send “${TICKETS[1]}” back` }).uncheck();
    await second.getByRole("button", { name: "Change the answer" }).click();
    await expect(second).toBeHidden();
    await open(hers, "home");
    await expect(hers.getByRole("link", { name: TICKETS[0] as string })).toHaveCount(0);
    await hers.getByRole("link", { name: TICKETS[1] as string }).first().click();
    await expect(hers.getByText("An answer behind it was changed since")).toBeVisible();
    await expect(hers.getByText("24 cm").first()).toBeVisible();
  } finally {
    if (provider) await boss.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});
