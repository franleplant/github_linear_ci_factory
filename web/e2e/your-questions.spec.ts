import { expect, look, say, test } from "./film";
import { Agent, org, signIn } from "./product";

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
  await expect(row).toContainText("Only you were asked to decide this.");
  await say(page, "Two agents have their answer. The third question is still there, by itself.");
  await row.getByRole("link").click();
  await open.getByRole("radio", { name: /^Keep it/ }).check();
  await open.getByRole("button", { name: /Keep it/ }).click();
  await expect(row).toHaveCount(0);
  const chosen = async (name: string) => (await agents[name]!.use("decisions_get", { decision: asked[name] })).decision.chosen as number;
  expect([await chosen("Anvil"), await chosen("Bellows"), await chosen("Tongs")]).toEqual([0, 0, 1]);
  await look(page);
});
