import { expect, look, say, test } from "./film";
import { member } from "./person";
import { Agent, open, signIn } from "./product";

test.use({ full: false });

test("the overview of agents puts what waits for you first, once for all that wait for the same", { tag: "@film" }, async ({ page, request, browser }) => {
  const boss = Agent.owner(request);
  const me = (await boss.use("access_me", {})).id as string;
  const [handle, question, other] = ["kite-yard", "May kites fly over the river?", "Is the red silk ours?"];
  await boss.use("access_create_team", { name: "Kite yard", handle, visibility: "organization" });
  const orla = await member(browser, "Orla Kite");
  await boss.use("access_give", { place: `team:${handle}`, to: { member: orla.id }, level: "write" });
  const ask = async (name: string, words: string, whom: string): Promise<void> => {
    const agent = await Agent.join(request, name, handle);
    const { id: ticket } = await boss.use("tickets_create", { team: handle, title: `A kite of ${name}`, unrelated: true });
    await agent.use("tickets_claim", { ticket });
    const options = [{ label: "Yes", consequence: "I go on" }, { label: "No", consequence: "I leave it" }];
    await agent.use("decisions_ask", { conversation: `ticket:${ticket}`, question: words, options, recommended: 0, ask: [whom], about: [`ticket:${ticket}`] });
  };
  await ask("String winder", question, me);
  await ask("Tail maker", question, me);
  await ask("Silk cutter", other, orla.id);

  await signIn(page, "agents");
  const part = (name: string) => page.locator(".who-works > section, .who-works > details").filter({ has: page.getByRole("heading", { name }) });
  const line = page.getByRole("list", { name: "Waiting for you" }).getByRole("listitem").filter({ hasText: question });
  await expect(line).toContainText("2 agents");
  await expect(page.getByRole("list", { name: "Waiting for you" })).not.toContainText(other);
  await say(page, "Three agents cannot go on. Two ask Sam the same, and that is one line.");
  await part("Waiting for others").getByRole("heading").click();
  const theirs = page.getByRole("list", { name: "Waiting for others" }).getByRole("listitem").filter({ hasText: other });
  await expect(theirs).toContainText("Silk cutter");
  await expect(theirs).toContainText("Orla Kite");
  await say(page, "The third waits for Orla, so it is under what others have to do.");
  await look(page);

  await line.getByRole("link", { name: question }).click();
  await page.getByRole("button", { name: "Answer together" }).click();
  await say(page, "One press leads to the question, and one answer settles it for both.");
  await open(page, "agents");
  await expect(part("Waiting for others")).toBeVisible();
  await expect(page.getByText(question)).toHaveCount(0);
});
