import { expect, say, test } from "./film";
import { Agent, open, signIn } from "./product";

test("something is saved with a note, and comes back when it is over", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Orchard", handle: "orchard", visibility: "organization" }).catch(() => undefined);
  const agent = await Agent.join(request, "Pruner", "orchard");
  const id = (await agent.use("tickets_create", { team: "orchard", title: "Graft the quince tree" })).id as string;
  await signIn(page);
  await open(page, `at/ticket:${id}`);
  await say(page, "Sam wants to come back to this once it is done.");
  await page.getByRole("button", { name: "Save for later", exact: true }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("textbox", { name: "Note" }).fill("Then order the stakes");
  await dialog.getByRole("combobox", { name: "Remind me" }).selectOption("over");
  await dialog.getByRole("button", { name: "Save", exact: true }).click();
  await expect(page.getByRole("button", { name: "Saved", exact: true })).toBeVisible();

  await agent.use("tickets_cancel", { ticket: id, reason: "It was grafted last year." });
  await open(page, "inbox");
  const row = page.getByRole("listitem").filter({ hasText: "Graft the quince tree" }).first();
  await expect(row).toContainText("This is over now, and you asked to be reminded then.");
  await say(page, "It is over, so it is in the inbox.");
  await page.getByRole("link", { name: "Saved", exact: true }).click();
  await expect(page.getByRole("list", { name: "What you saved" })).toContainText("Then order the stakes");
  await page.screenshot({ path: "../evidence-out/saved.png" });
  await page.getByRole("button", { name: /Do not keep.*quince|quince.*Do not keep/ }).click();
  await expect(page.getByText("You saved nothing yet")).toBeVisible();
});
