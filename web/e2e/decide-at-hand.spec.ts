// Someone answers what an agent asks from Now (CHAT-9, LIFE-6, NAV-2): in their own words where no option
// fits, and differently once they know better. The agent, which works elsewhere, hears each answer with the
// next thing that it does.
import { expect, test } from "./film";
import { member } from "./person";
import { Agent, asSam, open } from "./product";

test.use({ video: "off", full: false });

test("an answer in one's own words, and a better one later, both reach the agent that asked", async ({ page, request, browser }) => {
  test.setTimeout(120_000);
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Lamp keepers", handle: "lamp-keepers", visibility: "organization" });
  const nora = await member(browser, "Nora Lampe");
  await boss.use("access_give", { place: "team:lamp-keepers", to: { member: nora.id }, level: "write" });
  const keeper = await Agent.join(request, "Lamp keeper", "lamp-keepers");
  await asSam(request, "access_set_sponsor", { agent: keeper.id, sponsor: { member: nora.id } });
  const { id: ticket } = await boss.use("tickets_create", { team: "lamp-keepers", title: "Light the harbor at night" });
  const { id: asked } = await keeper.use("decisions_ask", { conversation: `ticket:${ticket}`, question: "Which lamps do we buy?", options: [{ label: "Oil", consequence: "Cheap, and someone fills them every day" }, { label: "Gas", consequence: "Needs a pipe" }], recommended: 0, ask: [nora.id], about: [`ticket:${ticket}`] });
  expect((await keeper.use("access_me", {}))._answers).toBeUndefined();

  await page.context().addCookies(nora.cookies);
  await open(page, "home");
  await page.locator(".home-row", { hasText: "Which lamps do we buy?" }).getByRole("link").click();
  const now = page.getByRole("article", { name: "Which lamps do we buy?" });
  // Its number chooses it, and there is somewhere to write at once.
  await now.getByRole("radio", { name: "Oil" }).focus();
  await page.keyboard.press("3");
  await expect(now.getByRole("radio", { name: "Something else" })).toBeChecked();
  await expect(now.getByLabel("Your answer")).toBeFocused();
  // Nothing is sent without a word.
  await page.keyboard.press("Enter");
  await expect(now).toBeVisible();
  await page.keyboard.type("Neither. What would electric ones cost?");
  await page.keyboard.press("Enter");
  const said = page.locator(".toast").filter({ hasText: "Answered: Neither. What would electric ones cost?" });
  await expect(said).toBeVisible();
  await said.getByRole("link", { name: "Change" }).click();

  const card = page.getByRole("group", { name: "Decision" });
  await expect(card).toContainText("Decided: Neither. What would electric ones cost?");
  await expect(card).toContainText("is told with the next thing it does here.");
  const heard = (await keeper.use("access_me", {}))._answers.items;
  expect(heard).toMatchObject([{ decision: asked, answer: "Neither. What would electric ones cost?", own_words: true, answered_by: "Nora Lampe" }]);
  expect((await keeper.use("access_me", {}))._answers).toBeUndefined();
  await expect(card).toContainText("was told");

  await card.getByRole("button", { name: "Change the answer" }).click();
  const form = page.getByRole("dialog", { name: "Change the answer" });
  await expect(form.getByRole("radio", { name: /^Neither/ })).toBeChecked();
  await form.getByRole("radio", { name: "Gas" }).check();
  await form.getByLabel("Why").fill("The pipe is there already");
  await form.getByRole("button", { name: "Change the answer" }).click();
  await expect(card).toContainText("Decided at first: Neither.");
  await expect(card).toContainText("Decided: Gas");
  await expect(card.getByRole("button", { name: "Change the answer" })).toBeHidden();
  expect((await keeper.use("access_me", {}))._answers.items).toMatchObject([{ answer: "Gas", instead_of: "Neither. What would electric ones cost?", why: "The pipe is there already" }]);
});
