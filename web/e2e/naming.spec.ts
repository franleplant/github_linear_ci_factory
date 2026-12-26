// Tickets and projects are named in forms by their words. Nobody has to know an id.
import { expect, test } from "./film";
import { Agent, open, signIn } from "./product";

test("what a customer asked for is linked by the words of a ticket, or by its pasted address", async ({ page, request }) => {
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { handle: "quarry", name: "Quarry" });
  const make = (title: string) => owner.use("tickets_create", { team: "quarry", title, unrelated: true });
  const crane = await make("Grease the slewing crane");
  const siren = await make("Sound the blasting siren twice");
  const customer = await owner.use("customers_save", { name: "Marble and Sons" });

  await signIn(page);
  await open(page, `plans/customers/${customer.id}`);
  await page.getByRole("button", { name: "Record a request" }).click();
  const form = page.getByRole("dialog", { name: "Record a request" });
  await form.getByLabel("What they ask for").fill("The crane squeals.");
  const field = form.getByRole("combobox", { name: "Tickets and projects" });
  await field.pressSequentially("slewing");
  await page.getByRole("option", { name: /Grease the slewing crane/ }).waitFor();
  await page.screenshot({ path: "../evidence-out/naming-offers.png" });
  await field.press("ArrowDown");
  await field.press("Enter");
  await expect(form.getByRole("listitem").filter({ hasText: "Grease the slewing crane" })).toBeVisible();
  await expect(field).toHaveValue("");
  // An id, or the address of the page, still does.
  await field.fill(`https://plumbline.example/acme/tickets/t/${siren.id}`);
  await page.getByRole("option", { name: /Sound the blasting siren twice/ }).click();
  await expect(form.getByRole("button", { name: "Leave out" })).toHaveCount(2);
  await page.screenshot({ path: "../evidence-out/naming-chosen.png" });
  await form.getByRole("button", { name: "Record", exact: true }).click();
  await expect(form).toHaveCount(0);
  await expect(page.getByRole("link", { name: /Sound the blasting siren twice/ })).toBeVisible();

  await page.getByRole("button", { name: "Edit request" }).click();
  const again = page.getByRole("dialog", { name: "Edit request" });
  await again.getByRole("listitem").filter({ hasText: "siren" }).getByRole("button", { name: "Leave out" }).click();
  await again.getByRole("button", { name: "Save" }).click();
  await expect(again).toHaveCount(0);
  await expect(page.getByRole("link", { name: /Sound the blasting siren twice/ })).toHaveCount(0);
  const kept = await owner.use("customers_get", { customer: customer.id });
  expect(kept.requests[0].about).toEqual([`ticket:${crane.id}`]);
});

test("a document and a message offer tickets by their words and people by their names", async ({ page, request }) => {
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { handle: "casting", name: "Casting" });
  const cupola = await owner.use("tickets_create", { team: "casting", title: "Reline the cupola furnace", unrelated: true });
  const smith = await Agent.join(request, "Tapper", "casting");
  expect(smith).toBeTruthy();
  const part = (name: string) => `## ${name}\n\n${"The iron is poured before it cools, and never after.\n\n".repeat(12)}`;
  const doc = await owner.use("documents_create", { title: "How we pour", team: "casting", text: `# Pouring\n\n${part("Melting")}${part("Moulds")}${part("Cooling")}` });

  await signIn(page);
  await open(page, "docs");
  await expect(page.getByRole("listitem").filter({ hasText: "How we pour" })).toContainText("Casting");
  // On a slow connection the contents are there before the text.
  await page.route(/\/Editor-[^/]*\.js$/, async (route) => {
    await new Promise((done) => setTimeout(done, 1500));
    await route.continue();
  });
  await open(page, `docs/d/${doc.id}`);
  const text = page.getByRole("textbox", { name: "Text of the document" });
  // A long text says what is in it, and leads there.
  await page.getByRole("navigation", { name: "Contents" }).getByRole("button", { name: "Cooling" }).click();
  const heading = text.locator(".h2", { hasText: "Cooling" });
  await expect(heading).toBeInViewport();
  await expect(text).toBeFocused();
  await expect(page.getByRole("navigation", { name: "Contents" })).toBeInViewport();
  await page.keyboard.press("End");
  await page.keyboard.type("\n\nFirst #cupola", { delay: 30 });
  await expect(page.getByRole("option", { name: /Reline the cupola furnace/ })).toBeVisible();
  // Until the answer to the last letter is there the list is dimmed, and Enter begins a new line.
  await expect(page.locator(".cm-tooltip-autocomplete:not(.cm-tooltip-autocomplete-disabled)")).toBeVisible();
  // A list that opened less than 75 ms ago does not take Enter, so that nobody chooses what they have not seen.
  await page.waitForTimeout(150);
  await page.screenshot({ path: "../evidence-out/naming-document.png" });
  await page.keyboard.press("Enter");
  await page.keyboard.type("is for @tapp", { delay: 30 });
  await page.getByRole("option", { name: /Tapper/ }).click();
  await expect(page.locator(".saving")).toHaveText("Saved");
  await expect.poll(async () => (await owner.use("documents_get", { document: doc.id })).document.text).toContain(`First #${cupola.id} is for @tapper `);

  const channel = await owner.use("chat_create_channel", { name: "foundry-talk", members: [] });
  await open(page, `chat/c/${channel.id}`);
  const box = page.getByRole("textbox", { name: "Write to foundry-talk" });
  // Before that it is there, but hidden, and cannot take the focus.
  await expect(box).toBeVisible();
  await box.pressSequentially("Who takes #cupola");
  await page.getByRole("option", { name: /Reline the cupola furnace/ }).waitFor();
  await page.screenshot({ path: "../evidence-out/naming-message.png" });
  await box.press("Enter");
  await expect(box).toHaveValue(`Who takes #${cupola.id} `);
  await box.press("Enter");
  await expect(page.getByRole("link", { name: /Reline the cupola furnace/ }).first()).toBeVisible();

  // So does every field of several lines, and Escape closes the list and not the dialog around it.
  await open(page, "plans");
  await page.getByRole("button", { name: /^New project/ }).click();
  const form = page.getByRole("dialog");
  const goal = form.getByRole("textbox", { name: /^Goal/ });
  await goal.pressSequentially("Finish #cupola");
  await page.getByRole("option", { name: /Reline the cupola furnace/ }).waitFor();
  await page.screenshot({ path: "../evidence-out/naming-field.png" });
  await goal.press("Escape");
  await expect(page.getByRole("listbox", { name: "Suggestions" })).toHaveCount(0);
  await expect(form).toBeVisible();
  await goal.pressSequentially(" with @tapp");
  await page.getByRole("listbox", { name: "Suggestions" }).getByRole("option", { name: /Tapper/ }).waitFor();
  await goal.press("Enter");
  await expect(goal).toHaveValue("Finish #cupola with @tapper ");
});
