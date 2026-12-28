import { expect, look, say, test } from "./film";
import { Agent, org, signIn, toInbox } from "./product";

test("the same question from several agents is answered once, and one can be left out", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Foundry", handle: "foundry", visibility: "organization" }).catch(() => undefined);
  const me = (await boss.use("access_me", {})).id;
  const said: Record<string, string> = { Anvil: "Melts the old bell", Bellows: "Melts the spare parts", Tongs: "Melts the church gate" };
  const asked: Record<string, string> = {};
  const agents: Record<string, Agent> = {};
  for (const [name, consequence] of Object.entries(said)) {
    const agent = await Agent.join(request, name, "foundry");
    const { id } = await boss.use("tickets_create", { team: "foundry", title: `Cast for ${name}` });
    const question = "Can I melt the scrap bronze?";
    const options = [{ label: "Melt it", consequence }, { label: "Keep it" }];
    agents[name] = agent;
    asked[name] = (await agent.use("decisions_ask", { conversation: `ticket:${id}`, question, options, recommended: 0, ask: [me] })).id;
  }
  await signIn(page);
  const row = page.locator(".home-row", { hasText: "melt the scrap bronze" });
  await expect(row).toHaveCount(1);
  await expect(row).toContainText("3 ask the same");
  // Where people talk it is there once as well, and leads to where one answer settles it.
  await page.goto(`/${org}/chat/decisions`);
  const talked = page.locator(".decision-row", { hasText: "melt the scrap bronze" });
  await expect(talked).toHaveCount(1);
  await expect(talked).toContainText("2 more ask the same.");
  await talked.getByRole("link", { name: "Answer them together" }).click();
  const open = page.getByRole("article");
  await expect(open).toContainText("One answer settles it for all of them.");
  for (const consequence of Object.values(said)) await expect(open).toContainText(consequence);
  await say(page, "Three agents have the same question, so Sam sees it once, with what each of them would do.");
  await page.screenshot({ path: "../evidence-out/home-same-question.png" });
  await open.getByRole("checkbox", { name: /^Answer Tongs/ }).uncheck();
  await say(page, "Sam does not want the church gate melted, and leaves that one out.");
  await open.getByRole("button", { name: /Melt it/ }).click();
  await toInbox(page);
  await expect(row).toContainText("Only you were asked to decide this.");
  await say(page, "Two agents have their answer. The third question is still there, by itself.");
  await row.getByRole("link").click();
  await expect(open.locator(".home-options li", { hasText: "Melt it" })).toContainText("You answered this for Foundry");
  await open.getByRole("radio", { name: /^Keep it/ }).check();
  await open.getByRole("button", { name: /Keep it/ }).click();
  await expect(page.getByText(/^Answered: Keep it/)).toBeVisible();
  await toInbox(page);
  await expect(row).toHaveCount(0);
  const chosen = async (name: string) => (await agents[name]!.use("decisions_get", { decision: asked[name] })).decision.chosen as number;
  expect([await chosen("Anvil"), await chosen("Bellows"), await chosen("Tongs")]).toEqual([0, 0, 1]);
  // Asked once more, it comes with where the agent looked and what was decided.
  const { id: later } = await boss.use("tickets_create", { team: "foundry", title: "Cast the handles" });
  const options = [{ label: "Melt it" }, { label: "Keep it" }];
  const again = await agents.Anvil!.use("decisions_ask", { conversation: `ticket:${later}`, question: "Can I melt the scrap bronze now?", options, ask: [me], looked_up: [`ticket:${later} does not say.`] });
  await page.goto(`/${org}/at/decision:${again.id}`);
  const known = page.locator(".decision-known:not(.looked)");
  await expect(known).toContainText("answered this before");
  await expect(known.getByRole("link", { name: "That question" })).toHaveCount(3);
  await expect(page.locator(".decision-known.looked")).toContainText("Cast the handles");
  await say(page, "Asked again, the question brings the earlier answers, and says where the agent looked first.");
  await page.screenshot({ path: "../evidence-out/known-already.png" });
  // What someone wrote down answers the next one, on Now and on its own page.
  await boss.use("documents_create", { team: "foundry", title: "Rules of the foundry", text: "Aprons hang by the door.\n\nThe furnace never burns overnight without a watchman." });
  const { id: night } = await boss.use("tickets_create", { team: "foundry", title: "Cast the long beam" });
  const third = await agents.Bellows!.use("decisions_ask", { conversation: `ticket:${night}`, question: "May the furnace burn overnight without a watchman?", options: [{ label: "Let it burn" }, { label: "Put it out" }], ask: [me] });
  await expect.poll(async () => (await boss.use("search_known", { question: `decision:${third.id}` })).passages.length).toBe(1);
  await page.goto(`/${org}/home?need=decision-decision:${third.id}`);
  await expect(page.locator(".home-open .told-already")).toContainText("never burns overnight without a watchman");
  await say(page, "The next question is answered already, in a document that the agent could have read.");
  await page.screenshot({ path: "../evidence-out/written-now.png" });
  await page.goto(`/${org}/at/decision:${third.id}`);
  await expect(page.locator(".decision .told-already").getByRole("link", { name: /Rules of the foundry/ })).toBeVisible();
  await page.screenshot({ path: "../evidence-out/written-card.png" });
  await page.goto(`/${org}/agents/a/${(await agents.Anvil!.use("access_me", {})).id}`);
  const side = page.locator(".side-block", { hasText: "Its questions in 12 weeks" });
  await expect(side).toContainText("2 times");
  await expect(side).toContainText("1 of 1");
  await page.screenshot({ path: "../evidence-out/how-much-it-asks.png" });
  await look(page);
});
