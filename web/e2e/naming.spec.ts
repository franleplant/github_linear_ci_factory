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
