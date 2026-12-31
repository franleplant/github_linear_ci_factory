import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { member } from "./person";
import { Agent, open } from "./product";

test.use({ full: false });

test("a person adds an agent like one that works, and sees that it cannot do what it is said to", { tag: "@film" }, async ({ page, request, browser }) => {
  const owner = Agent.owner(request);
  const mind = new Mind((turn, messages): Line => {
    const all = JSON.stringify(messages);
    const ticket = /ticket:([a-z0-9]+) was assigned to you/.exec(all)?.[1] ?? "";
    if (turn === 0) return { uses: [["use", { operation: "tickets.context", input: { ticket } }]] };
    if (all.includes("You are Enamel painter 2")) return { uses: [["finish", { outcome: "failed", summary: "I have no brush.", not_done: ["All of it."] }]] };
    return { uses: [["finish", { outcome: "done", summary: "It is painted." }]] };
  }, 100);
  let provider: { id: string } | undefined;
  try {
    await owner.use("access_create_team", { handle: "enamel-yard", name: "Enamel yard" });
    provider = await owner.use("providers_connect", { kind: "compatible", name: "Models for the enamel yard", address: await mind.start(), models: [{ name: "enamel-large", context: 200_000, output: 4000, costs: { input: 3, output: 15 } }] });
    const lena = await member(browser, "Lena Kilner");
    await owner.use("access_give", { place: "team:enamel-yard", to: { member: lena.id }, level: "manage" });
    const text = `name = "Enamel painter"\nmodel = "enamel-large"\ninstructions = "Paint."\ntools = ["tickets.*"]\nmay = { write = ["team:enamel-yard"] }`;
    const painter = (await owner.use("agents_save", { text })).agent.id as string;
    await owner.use("access_set_sponsor", { agent: painter, sponsor: { member: lena.id } });
    await owner.use("tickets_can_do", { member: painter, add: ["painting"] });
    const tickets: string[] = [];
    for (const title of ["Paint the jug", "Paint the lid"]) tickets.push((await owner.use("tickets_create", { team: "enamel-yard", title, unrelated: true, needs: ["painting"] })).id);

    await page.context().addCookies(lena.cookies);
    await open(page, `agents/a/${painter}`);
    await page.getByRole("button", { name: "Details", exact: true }).click();
    await page.getByRole("button", { name: "Add another like it" }).click();
    const dialog = page.getByRole("dialog", { name: "Add another like it" });
    await expect(dialog.getByLabel("Name")).toHaveValue("Enamel painter 2");
    await say(page, "One agent paints well. Another one like it takes a name and nothing else.");
    await look(page);
    await dialog.getByRole("button", { name: "Add", exact: true }).click();
    await expect(page.getByRole("heading", { name: "Enamel painter 2" })).toBeVisible();
    await expect(page.locator("summary").filter({ hasText: "Skills" })).toContainText("painting");
    await look(page);
    const second = page.url().split("/").pop() ?? "";

    await owner.use("tickets_give", { ticket: tickets[0], agent: second, more: [tickets[1]] });
    await expect(page.locator("summary").filter({ hasText: "Skills" })).toContainText("Gave up what needs it: painting", { timeout: 60_000 });
    await page.getByRole("heading", { name: "Skills" }).click();
    await expect(page.getByText("0 done, 2 given up")).toBeVisible();
    await say(page, "It gave up both tickets that need painting, so it gets no more of them by itself.");
    await look(page);
    await page.getByRole("button", { name: "Let it try again" }).click();
    await expect(page.getByRole("button", { name: "Let it try again" })).toBeHidden();
    await expect(page.locator("summary").filter({ hasText: "Skills" })).not.toContainText("Gave up");
  } finally {
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});
