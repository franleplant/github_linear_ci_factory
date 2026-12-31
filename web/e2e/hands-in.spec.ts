import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { member } from "./person";
import { Agent, asSam, open } from "./product";
import { Machine } from "./stand-in";

test.use({ full: false });

test("an agent holds its ticket while it works, and what it says is done waits for a person", { tag: "@film" }, async ({ page, request, browser }) => {
  const owner = Agent.owner(request);
  const mind = new Mind((): Line => ({ thought: "One more plank is planed.", uses: [] }), 100);
  let provider: { id: string } | undefined;
  try {
    await owner.use("access_create_team", { handle: "plank-yard", name: "Plank yard" });
    provider = await owner.use("providers_connect", { kind: "compatible", name: "Models for the plank yard", address: await mind.start(), models: [{ name: "plank-large", context: 200_000, output: 4000, costs: { input: 3, output: 15 } }] });
    const vera = await member(browser, "Vera Joiner");
    await owner.use("access_give", { place: "team:plank-yard", to: { member: vera.id }, level: "manage" });
    await asSam(request, "agent_programs.set", { name: "plank-coder", image: `registry.example.com/plank/coder@sha256:${"7a".repeat(32)}`, command: "work", speaks: "compatible" });
    const text = `name = "Plank planer"\nmodel = "plank-large"\nprogram = "plank-coder"\nhands = ["read", "change", "run"]\ninstructions = "You plane planks."\ntools = ["tickets.*"]\nmay = { write = ["team:plank-yard"] }\nlimits = { dollars = 5 }`;
    const agent = (await owner.use("agents_save", { text })).agent.id as string;
    await owner.use("access_set_sponsor", { agent, sponsor: { member: vera.id } });
    const machine = await Machine.attach(request, owner, "plank-bench", "team:plank-yard");
    const title = "Plane the planks of the old gate";
    const ticket = (await owner.use("tickets_create", { team: "plank-yard", title, unrelated: true })).id as string;

    await page.context().addCookies(vera.cookies);
    await open(page, `tickets/t/${ticket}`);
    const state = page.locator("header").filter({ has: page.getByRole("heading", { name: title }) });
    await page.getByRole("button", { name: "Give to Plank planer" }).click();
    const works = async (says: string) => {
      const attempt = await machine.take();
      const errand = await machine.errand(attempt);
      await expect(state).toContainText("In progress");
      await expect(state).toContainText("Plank planer");
      return () => machine.did(attempt, errand.number, says);
    };
    const first = await works("All planks are planed.");
    await say(page, "The agent has begun. Its ticket says so at once, and nobody else can take it.");
    await look(page);
    await expect(page.getByRole("button", { name: "Claim" })).toHaveCount(0);

    await first();
    const notice = page.getByText("The agent says that this is done");
    await expect(notice).toBeVisible({ timeout: 30_000 });
    await expect(page.getByText("All planks are planed.")).toBeVisible();
    await expect(state).toContainText("In review");
    await say(page, "It says that it is done. That is its word, so the ticket waits in review for a person.");
    await look(page);

    await page.getByRole("button", { name: "Send back", exact: true }).click();
    await page.getByLabel("What is wrong or missing").fill("The back is still rough.");
    await page.getByRole("button", { name: "Send back", exact: true }).last().click();
    const second = await works("The back is planed too.");
    await expect(notice).toHaveCount(0);
    await say(page, "Vera saw that something was missing. She sent it back and said what.");
    await second();
    await expect(notice).toBeVisible({ timeout: 30_000 });

    await open(page, "");
    const need = page.getByRole("list", { name: "Look at this first" }).getByRole("link", { name: title });
    await need.click();
    await expect(page.getByText("Plank planer says that this is done. Look at it, and finish it if it is.")).toBeVisible();
    await expect(page.getByText("The back is planed too.")).toBeVisible();
    await say(page, "The same waits in Vera's inbox, with what the agent said.");
    await look(page);
    await page.getByRole("button", { name: "Finish", exact: true }).click();
    await expect(page.getByRole("link", { name: title })).toHaveCount(0);
    expect((await owner.use("tickets_get", { ticket })).ticket.category).toBe("done");
    await say(page, "Finished, because a person said so.");
  } finally {
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    await asSam(request, "agent_programs.remove", { name: "plank-coder" }).catch(() => undefined);
    mind.stop();
  }
});
