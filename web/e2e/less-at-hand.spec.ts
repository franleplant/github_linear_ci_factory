// What a page shows before anyone asks for more (NAV-12): one question once, however many agents ask it,
// one line for each piece of work that seems the same, and one line for each kind of notice. What is
// folded away is one click further, and what warns is not folded.
import { expect, test } from "./film";
import { member } from "./person";
import { Agent, asSam, open } from "./product";

test.use({ video: "off", full: false });

test("the same thing from many agents takes the room of one, and the rest is a click away", async ({ page, request, browser }) => {
  test.setTimeout(120_000);
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Bell founders", handle: "bell-founders", visibility: "organization" });
  const vera = await member(browser, "Vera Klok");
  await boss.use("access_give", { place: "team:bell-founders", to: { member: vera.id }, level: "write" });
  const question = "May we buy tin from the second supplier?";
  const tickets: string[] = [];
  let last: Agent | undefined;
  for (const bell of ["north", "south", "east", "west", "middle", "small"]) {
    const agent = await Agent.join(request, `Founder of the ${bell} bell`, "bell-founders");
    await asSam(request, "access_set_sponsor", { agent: agent.id, sponsor: { member: vera.id } });
    const { id } = await boss.use("tickets_create", { team: "bell-founders", title: `Cast the great bronze bell for the harbor tower (${bell})` });
    await agent.use("tickets_claim", { ticket: id });
    await agent.use("decisions_ask", { conversation: `ticket:${id}`, question, options: [{ label: "Yes" }, { label: "No" }], recommended: 0, ask: [vera.id] });
    tickets.push(id);
    last = agent;
  }
  await page.context().addCookies(vera.cookies);

  // Six agents ask the same. It can be answered once, and the others are a line each.
  await open(page, "chat/mentions");
  const cards = page.getByRole("group", { name: "Decision" });
  await expect(page.getByText("The same question as above")).toHaveCount(5);
  await expect(cards).toHaveCount(1);
  await expect(page.getByText("5 more ask the same.")).toBeVisible();
  await expect(cards.getByRole("button", { name: /^Yes/ })).toBeVisible();
  await expect(cards.getByRole("button", { name: "Hand over" })).toBeHidden();
  await cards.getByText("Its goal, or hand it over").click();
  await expect(cards.getByRole("button", { name: "Hand over" })).toBeVisible();

  // Three of five that seem the same, and how to settle one after a click.
  await open(page, `tickets/t/${tickets[5]}`);
  const others = page.locator("section").filter({ has: page.getByRole("heading", { name: "Others work on the same" }) });
  await expect(others.getByRole("listitem")).toHaveCount(3);
  await expect(others.getByRole("button", { name: "Both go on" })).toHaveCount(0);
  await others.getByRole("button", { name: "Compare" }).first().click();
  await expect(others.getByRole("button", { name: "Both go on" })).toBeVisible();
  await others.getByRole("button", { name: "2 more" }).click();
  await expect(others.getByRole("listitem")).toHaveCount(5);
  // The agent that begins is told of three too, and that there are more.
  const start = JSON.stringify(await last?.use("tickets_context", { ticket: tickets[5] }));
  expect(start.split("Others work on the same").length - 1).toBe(3);
  expect(start).toContain("2 more that seem to be the same");

  // In a list the square says that it is an agent, and a screen reader is told so in words.
  await open(page, "tickets/bell-founders");
  const row = page.getByRole("listitem").filter({ hasText: "Founder of the north bell" });
  await expect(row).toContainText("Agent");
  expect((await row.locator(".who > .tag").boundingBox())?.width).toBeLessThanOrEqual(1);

  // One line for each kind of notice. Where it depends on who it comes from, that opens, and one press sets all three.
  await open(page, "inbox/settings");
  await expect(page.getByRole("checkbox", { name: "Requests, From agents: Email" })).toHaveCount(0);
  await page.getByRole("button", { name: "Requests: Email, some" }).click();
  const agents = page.getByRole("checkbox", { name: "Requests, From agents: Email" });
  await expect(agents).not.toBeChecked();
  await agents.check();
  await expect(agents).toBeChecked();
  const all = page.getByRole("checkbox", { name: "News: Email" });
  await all.check();
  await expect(all).toBeChecked();
  await page.reload();
  await expect(all).toBeChecked();
});
