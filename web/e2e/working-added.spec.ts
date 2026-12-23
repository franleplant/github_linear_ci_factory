import { expect, look, say, test } from "./film";
import { Agent, open, signIn } from "./product";

test("a person sees that an agent added another, that it pauses with it, and takes it over", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { handle: "archive", name: "Archive" });
  const maker = await Agent.join(request, "Archivist", "archive");
  const text = 'name = "Shelver"\nabout = "Sorts old tickets"\ninstructions = "Sort old tickets by year."\ntools = ["tickets.*"]\nmay = { write = ["team:archive"] }';
  const { agent } = await maker.use("agents_save", { text });

  await signIn(page);
  await open(page, `agents/a/${maker.id}`);
  const added = page.getByRole("list", { name: "What it added" });
  await expect(added.getByRole("link", { name: "Shelver" })).toBeVisible();
  await say(page, "The agent Archivist made another agent, Shelver. Its page lists everything it added.");
  await page.screenshot({ path: "../evidence-out/added.png", fullPage: true });
  await added.getByRole("link", { name: "Shelver" }).click();
  const notice = page.getByRole("status").filter({ hasText: "no person has taken it over since" });
  await expect(notice).toContainText("Archivist");
  await say(page, "Shelver can do no more than Archivist may, and spends from its budget too.");
  await page.screenshot({ path: "../evidence-out/added-by.png", fullPage: true });

  await owner.use("access_remove_member", { member: maker.id });
  await expect(notice).toContainText("It is paused, because this agent is paused or gone");
  await say(page, "Archivist was just removed. Shelver stopped with it.");

  await notice.getByRole("button", { name: "Take over agent" }).click();
  const form = page.getByRole("dialog");
  await look(page);
  await form.getByRole("button", { name: "Take over agent" }).click();
  await expect(notice).toBeHidden();
  await say(page, "Sam read what it is for and takes it over. Now a person answers for it, and it works again.");
  expect((await owner.use("agents_get", { agent: agent.id })).tree.by).toEqual([]);
  await look(page);
});
