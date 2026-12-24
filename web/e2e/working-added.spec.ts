import { expect, look, say, test } from "./film";
import { Agent, open, signIn } from "./product";

test("a person sees that an agent added another, that it pauses with it, and takes it over", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { handle: "shelves", name: "Shelves" });
  const maker = await Agent.join(request, "Cataloguer", "shelves");
  // Whoever adds agents manages the organization, and so can an agent.
  await owner.use("access_set_role", { member: maker.id, role: "admin" });
  const text = 'name = "Shelver"\nabout = "Sorts old tickets"\ninstructions = "Sort old tickets by year."\ntools = ["tickets.*"]\nmay = { write = ["team:shelves"] }';
  const { agent } = await maker.use("agents_save", { text });

  await signIn(page);
  await open(page, `agents/a/${maker.id}`);
  const added = page.getByRole("list", { name: "What it added" });
  await expect(added.getByRole("link", { name: "Shelver" })).toBeVisible();
  await say(page, "The agent Cataloguer made another agent, Shelver. Its page lists everything it added.");
  await page.screenshot({ path: "../evidence-out/added.png", fullPage: true });
  await added.getByRole("link", { name: "Shelver" }).click();
  const notice = page.getByRole("status").filter({ hasText: "no person has taken it over since" });
  await expect(notice).toContainText("Cataloguer");
  await say(page, "Shelver can do no more than Cataloguer may, and spends from its budget too.");
  await page.screenshot({ path: "../evidence-out/added-by.png", fullPage: true });

  await open(page, `agents/a/${maker.id}`);
  await page.getByRole("button", { name: "Pause", exact: true }).click();
  const form = page.getByRole("dialog");
  await form.getByLabel("Why").fill("It sorts tickets that are still open.");
  await form.getByRole("button", { name: "Pause", exact: true }).click();
  const paused = page.getByRole("listitem").filter({ hasText: "It sorts tickets that are still open." });
  await expect(paused).toContainText("Sam");
  await expect(maker.use("tickets_create", { team: "shelves", title: "Old lamps", unrelated: true })).rejects.toThrow(/still open/);
  await say(page, "Sam pauses Cataloguer and says why. It can do nothing now, and is told the reason.");
  await page.screenshot({ path: "../evidence-out/agent-paused.png", fullPage: true });
  await page.getByRole("button", { name: "Let agent go on" }).click();
  await expect(paused).toBeHidden();
  await maker.use("tickets_create", { team: "shelves", title: "Old lamps", unrelated: true });
  await say(page, "What a person paused only a person lets go on. Now it works again.");
  await added.getByRole("link", { name: "Shelver" }).click();
  await expect(notice).toBeVisible();

  await owner.use("access_remove_member", { member: maker.id });
  await expect(notice).toContainText("It is paused, because this agent is paused or gone");
  await say(page, "Cataloguer was just removed. Shelver stopped with it.");

  await notice.getByRole("button", { name: "Take over agent" }).click();
  await look(page);
  await form.getByRole("button", { name: "Take over agent" }).click();
  await expect(notice).toBeHidden();
  await say(page, "Sam read what it is for and takes it over. Now a person answers for it, and it works again.");
  expect((await owner.use("agents_get", { agent: agent.id })).tree.by).toEqual([]);
  await look(page);
});
