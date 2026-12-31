import { expect, look, say, test } from "./film";
import { member } from "./person";
import { Agent, open, org } from "./product";

test.use({ full: false });

test("an agent that works elsewhere asks whoever wrote the ticket, and says what it guessed", { tag: "@film" }, async ({ page, request, browser }) => {
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { handle: "ember-yard", name: "Ember yard" });
  const pia = await member(browser, "Pia Ember");
  await owner.use("access_give", { place: "team:ember-yard", to: { member: pia.id }, level: "write" });
  const nico = await Agent.join(request, "Sign helper", "ember-yard", "Works in a program of its own");
  await owner.use("access_set_sponsor", { agent: nico.id, sponsor: { member: pia.id } });
  await page.context().addCookies(pia.cookies);
  const made = await page.request.post(`/api/v1/${org}/tickets.create`, { data: { team: "ember-yard", title: "Renew the ember sign", unrelated: true } });
  const ticket = (await made.json()).output.id as string;

  const taken = await nico.use("tickets_claim_next", { team: "ember-yard" });
  expect(taken.ticket.id).toBe(ticket);
  const { epoch } = taken.ticket.hold;
  await nico.use("decisions_ask", {
    conversation: `ticket:${ticket}`,
    question: "What should be new about the ember sign?",
    options: [
      { label: "Only the paint", consequence: "I order the same red." },
      { label: "The whole sign", consequence: "I ask two makers for a price." },
    ],
    recommended: 0,
  });
  await open(page, "home");
  const first = page.getByRole("list", { name: "Look at this first" });
  await page.getByRole("link", { name: "What should be new about the ember sign?" }).first().click();
  await say(page, "The agent runs in a program of its own. It did not guess, and asks Pia, who wrote the ticket.");
  await look(page);
  await page.getByRole("radio", { name: /^Only the paint/ }).check();
  await page.getByRole("button", { name: "Answer Only the paint" }).click();
  await expect.poll(async () => JSON.stringify(await nico.use("tickets_context", { ticket }))).toContain("Decided: Only the paint");

  await nico.use("tickets_note", { ticket, epoch, progress: "The paint is ordered.", assumed: ["It is the same red as on the door."] });
  await nico.use("tickets_finish", { ticket, epoch });
  await open(page, "home");
  await first.getByRole("link", { name: "Renew the ember sign" }).click();
  await expect(page.getByText("It is the same red as on the door.").first()).toBeVisible();
  await say(page, "It is done, and says what nobody had told it. Pia sees that first.");
  await look(page);
  await page.getByRole("button", { name: "That is right" }).first().click();
  await expect.poll(async () => (await owner.use("tickets_get", { ticket })).word ?? null).toBeNull();
});
