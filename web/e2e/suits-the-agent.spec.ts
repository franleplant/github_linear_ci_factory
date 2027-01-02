import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { member } from "./person";
import { Agent, open } from "./product";

test.use({ full: false });

test("tickets go to the agents that can do them, and what is missing is put right in place", { tag: "@film" }, async ({ page, request, browser }) => {
  const owner = Agent.owner(request);
  const mind = new Mind((turn, messages): Line => {
    const ticket = /ticket:([a-z0-9]+) was assigned to you/.exec(JSON.stringify(messages))?.[1] ?? "";
    if (turn === 0) return { uses: [["use", { operation: "tickets.context", input: { ticket } }]] };
    return { uses: [["finish", { outcome: "done", summary: "It is done." }]] };
  }, 100);
  let provider: { id: string } | undefined;
  try {
    await owner.use("access_create_team", { handle: "porcelain-yard", name: "Porcelain yard" });
    provider = await owner.use("providers_connect", { kind: "compatible", name: "Models for the porcelain yard", address: await mind.start(), models: [{ name: "porcelain-large", context: 200_000, output: 4000, costs: { input: 3, output: 15 } }] });
    const vera = await member(browser, "Vera Kilner");
    await owner.use("access_give", { place: "team:porcelain-yard", to: { member: vera.id }, level: "manage" });
    const agents: string[] = [];
    for (const name of ["Porcelain drawer", "Porcelain writer"]) {
      const text = `name = "${name}"\nmodel = "porcelain-large"\ninstructions = "Help."\ntools = ["tickets.*"]\nmay = { write = ["team:porcelain-yard"] }`;
      const agent = (await owner.use("agents_save", { text })).agent.id as string;
      await owner.use("access_set_sponsor", { agent, sponsor: { member: vera.id } });
      agents.push(agent);
    }
    const make = async (title: string, more = {}) => (await owner.use("tickets_create", { team: "porcelain-yard", title, unrelated: true, ...more })).id as string;
    await make("Write to the clay mill");
    const vase = await make("Draw the vase", { needs: ["sketching"] });
    await make("Glue the handle", { needs: ["gluing"] });

    await page.context().addCookies(vera.cookies);
    await open(page, `agents/a/${agents[0]}`);
    await page.getByRole("heading", { name: "Skills" }).click();
    await page.getByRole("button", { name: "Change skills" }).click();
    await page.getByRole("dialog").getByLabel("Skills").fill("sketching");
    await say(page, "One agent draws. That is said once, in the words that tickets use.");
    await page.getByRole("dialog").getByRole("button", { name: "Save" }).click();
    await expect(page.getByRole("dialog")).toBeHidden();
    await look(page);

    await open(page, `tickets/t/${vase}`);
    await page.getByRole("button", { name: "Give to an agent" }).click();
    await expect(page.getByRole("menuitem").first()).toContainText("Porcelain drawer");
    await expect(page.getByRole("menuitem", { name: /Porcelain writer/ })).toContainText("lacks sketching");
    await say(page, "On a ticket, those that can do it come first, and what the others lack is beside them.");
    await look(page);
    await page.keyboard.press("Escape");

    await open(page, "agents");
    const free = page.getByRole("list", { name: "Free for work" }).getByRole("listitem").filter({ hasText: "Porcelain yard" });
    await free.getByRole("button", { name: "No agent there can do 1 of them" }).click();
    const gap = page.getByRole("dialog", { name: "What is missing" });
    await expect(gap.getByRole("link", { name: "Glue the handle" })).toBeVisible();
    await say(page, "One ticket suits nobody, which would otherwise show only after an agent gave it up.");
    await look(page);
    await gap.getByRole("button", { name: "Say who can" }).click();
    await page.getByRole("menuitem", { name: /Porcelain writer/ }).click();
    await expect(page.getByText(/Porcelain writer.* gets such tickets from now on/)).toBeVisible();
    await expect(gap).toBeHidden();

    await free.getByRole("button", { name: "Give out tickets" }).click();
    const dialog = page.getByRole("dialog", { name: "Give out tickets" });
    await expect(dialog.getByRole("listitem").filter({ hasText: "Porcelain drawer" })).toContainText("Draw the vase");
    await dialog.getByRole("checkbox", { name: "Then go on with the next ones" }).check();
    await say(page, "Each agent gets a ticket that it can do, and goes on with the next one.");
    await look(page);
    await dialog.getByRole("button", { name: "Give out", exact: true }).click();
    const next = page.getByRole("list", { name: "What comes next" }).getByRole("listitem").filter({ hasText: "Porcelain yard" });
    await expect(next.getByText("3 taken · 3 done")).toBeVisible({ timeout: 60_000 });
    await look(page);
    await next.getByRole("button", { name: "Stop" }).click();
  } finally {
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});
