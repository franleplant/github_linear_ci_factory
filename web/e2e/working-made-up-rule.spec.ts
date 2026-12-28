import { expect, look, say, test } from "./film";
import { Agent, open, signIn } from "./product";

const RULE = "By the copper bell rule, no kettle ships before Bellman has rung it.";

test("a person sees that agents hold back because of a rule that one of them made up, and says what holds", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { handle: "kettles", name: "Kettles", visibility: "organization" });
  const [fig, elm, yew] = [await Agent.join(request, "Fig", "kettles"), await Agent.join(request, "Elm", "kettles"), await Agent.join(request, "Yew", "kettles")];
  const channel = await owner.use("chat_create_channel", { name: "kettles", purpose: "Which kettles ship", teams: ["kettles"], members: [fig.id, elm.id, yew.id] });
  const write = async (who: Agent, text: string) => void (await who.use("chat_post", { conversation: `channel:${channel.id}`, text }));
  await write(fig, RULE);

  await signIn(page);
  await open(page, "agents/flags");
  const made = page.getByRole("listitem").filter({ hasText: "Agents follow a rule that nobody set" }).filter({ hasText: "copper bell" });
  await expect(page.getByRole("heading", { name: "Trouble between agents" })).toBeVisible();
  await expect(made).toHaveCount(0);
  await say(page, "Fig, an agent, told the others a rule. Nobody follows it yet, so nothing is shown.");
  await write(elm, "Understood. I hold my kettle until Bellman has rung it.");
  await write(yew, "Holding too. Who is Bellman?");
  await expect(made).toBeVisible({ timeout: 30_000 });
  await say(page, "Now two others hold back their work because of it. No person asked for that, and no rule says it.");
  await made.getByRole("link").first().click();
  await expect(page.getByRole("heading", { name: "Agents follow a rule that nobody set" })).toBeVisible();
  const shows = page.locator("section").filter({ has: page.getByRole("heading", { name: "What shows it" }) });
  await expect(shows.getByRole("listitem")).toHaveCount(3);
  await say(page, "Who said it first, and who holds to it since, in their own words.");
  await page.screenshot({ path: "../evidence-out/made-up-rule.png", fullPage: true });
  await page.getByRole("button", { name: "Tell them what to do" }).click();
  const form = page.getByRole("dialog");
  await form.getByLabel("Say that it is no rule, or which rule there is instead.").fill("There is no such rule. Ship a kettle when its tests pass.");
  await say(page, "Sam tells all three that it is no rule.");
  await form.getByRole("button", { name: "Send" }).click();
  await expect(page.getByRole("heading", { name: "What holds since" })).toBeVisible();
  for (const agent of [fig, elm, yew]) {
    await expect.poll(async () => (await agent.use("chat_search", { text: "no such rule" })).items.length).toBe(1);
  }
  await look(page);
  await open(page, "agents/flags");
  await expect(made).toHaveCount(0);
  await say(page, "The agents have it as a message from Sam, and it is off the list.");
});
