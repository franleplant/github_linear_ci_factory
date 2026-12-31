import { expect, look, say, test } from "./film";
import { member } from "./person";
import { Agent, open, org } from "./product";

test.use({ full: false });

test("whoever leads a goal sees what speaks against it before saying that it is reached", { tag: "@film" }, async ({ page, request, browser }) => {
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { handle: "cocoa-yard", name: "Cocoa yard" });
  const rita = await member(browser, "Rita Cocoa");
  await owner.use("access_give", { place: "team:cocoa-yard", to: { member: rita.id }, level: "manage" });
  const nico = await Agent.join(request, "Cocoa helper", "cocoa-yard", "Works in a program of its own");
  await owner.use("access_set_sponsor", { agent: nico.id, sponsor: { member: rita.id } });
  await page.context().addCookies(rita.cookies);
  const as = async (op: string, data: object) => {
    const r = await page.request.post(`/api/v1/${org}/${op}`, { data });
    expect(r.ok(), await r.text()).toBe(true);
    return (await r.json()).output;
  };
  const goal = (await as("projects.create", { name: "Order cocoa online", goal: "Customers order cocoa on our website and pay by card.", teams: ["cocoa-yard"], lead: rita.id, state: "active" })).id as string;
  const writes = async (title: string) => (await as("tickets.create", { team: "cocoa-yard", title, project: goal, unrelated: true })).id as string;
  const finishes = async (ticket: string, words: object) => {
    const { epoch } = (await nico.use("tickets_claim", { ticket })).hold;
    await nico.use("tickets_note", { ticket, epoch, progress: "Done.", ...words });
    await nico.use("tickets_finish", { ticket, epoch });
  };
  const [form, mail, tries, card] = [await writes("Build the cocoa form"), await writes("Send cocoa orders to the shop"), await writes("Ask cocoa customers to try it"), await writes("Pay for cocoa by card")];
  await finishes(form, { assumed: ["Nobody orders for the same day."] });
  await finishes(mail, { next: "Try it with two orders at once." });
  await finishes(tries, { findings: "One looked for a way to pay by card." });
  await as("tickets.cancel", { ticket: card, reason: "The bank needs three weeks." });

  await open(page, "home");
  await say(page, "An agent finished three tickets of a goal, and one was cancelled. Rita, who leads it, is asked one thing.");
  await look(page);
  await page.getByRole("link", { name: "Is it reached? Order cocoa online" }).first().click();
  await expect(page.getByText("Among them: 1 cancelled, 1 with something left, 1 built on a guess, 1 done only by an agent's word.").first()).toBeVisible();
  await look(page);

  await open(page, `plans/p/${goal}`);
  await expect(page.getByRole("heading", { name: "Is the goal reached?" })).toBeVisible();
  const against = page.getByRole("list", { name: "Cancelled, left or guessed" });
  const cancelled = against.getByRole("listitem").filter({ hasText: "Pay for cocoa by card" });
  await expect(cancelled).toContainText("The bank needs three weeks.");
  await expect(against.getByRole("listitem").filter({ hasText: "Something is left" })).toContainText("Try it with two orders at once.");
  await expect(against.getByRole("listitem").filter({ hasText: "Rests on a guess" })).toContainText("Nobody orders for the same day.");
  await say(page, "The goal says that customers pay by card. That ticket was cancelled, and the page says why.");
  await look(page);
  await page.getByRole("button", { name: /^Done on an agent's word/ }).or(page.locator("summary", { hasText: "Done on an agent's word" })).first().click();
  await expect(page.getByText("One looked for a way to pay by card.")).toBeVisible();
  await look(page);
  await cancelled.getByRole("button", { name: /Open again/ }).click();
  await expect(page.getByRole("list", { name: "Open tickets" })).toContainText("Pay for cocoa by card");
  await say(page, "So it is not reached. She opens the ticket again, and the goal goes on.");
  await look(page);

  await finishes(card, {});
  await page.reload();
  await page.getByRole("button", { name: "It is reached" }).click();
  await expect(page.getByRole("heading", { name: "What came of it" })).toBeVisible();
  await say(page, "Later it is paid by card too, and she says that the goal is reached. What was left stays there to read.");
  await look(page);
  await as("tickets.reopen", { ticket: card });
  await as("tickets.cancel", { ticket: card, reason: "The bank ended the contract." });
  await expect(page.getByText("Tickets were closed after it was marked as done by")).toBeVisible();
  await expect(against).toContainText("The bank ended the contract.");
  await say(page, "Then the bank ends the contract. What she said was about something else, so she is asked again.");
  await look(page);
  await page.getByRole("button", { name: "It is reached" }).click();
  await expect(page.getByRole("heading", { name: "What came of it" })).toBeVisible();
  await open(page, "home");
  await expect(page.getByRole("link", { name: /Order cocoa online|cocoa orders to the shop/ })).toHaveCount(0);
});
