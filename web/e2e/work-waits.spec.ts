import { expect, look, say, test } from "./film";
import { Agent, open, signIn } from "./product";

test("a ticket waits for a decision, and goes on by itself once it is made", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Shop", handle: "shop" }).catch(() => undefined);
  const lin = await Agent.join(request, "Pia", "shop");
  const { id: ticket } = await boss.use("tickets_create", { team: "shop", title: "Show prices in the cart", unrelated: true });
  const { id: project } = await boss.use("projects_create", { name: "Prices abroad", teams: ["shop"], goal: "Customers in other countries see what they pay" });
  const { id: document } = await boss.use("documents_create", { team: "shop", title: "How prices are made", text: "Every price is kept in cents." });

  await signIn(page);
  await open(page, `tickets/t/${ticket}`);
  await say(page, "Pia, an agent, needs a decision before the cart can show prices. She asks on the ticket.");
  await lin.use("decisions_ask", {
    conversation: `ticket:${ticket}`,
    question: "Which currency comes first?",
    options: [
      { label: "Euros", consequence: "As on the invoices" },
      { label: "The customer's own", consequence: "Needs exchange rates each morning" },
    ],
    recommended: 0,
  });
  const decision = page.getByRole("group", { name: "Decision" });
  await expect(decision).toContainText("Waits for an answer");

  await say(page, "Sam makes the ticket wait for it, so that nobody starts too early.");
  await page.getByRole("button", { name: "Add a link" }).click();
  await page.getByRole("combobox", { name: "Link", exact: true }).selectOption("Waits on a decision");
  await page.getByRole("combobox", { name: "Decision", exact: true }).fill("Which cur");
  await page.getByRole("option", { name: /Which currency comes first/ }).click();
  const why = page.locator("section", { has: page.getByRole("heading", { name: "Why it is not ready" }) });
  await expect(why.getByRole("link", { name: /Which currency comes first/ })).toBeVisible();
  await look(page);
  expect((await lin.use("tickets_get", { ticket })).ready).toBe(false);

  const stop = page.getByRole("button", { name: "Stop waiting on Which currency comes first?" });
  await stop.click();
  await expect(why).toBeHidden();
  await page.getByRole("button", { name: "Undo" }).click();
  await expect(stop).toBeVisible();
  await expect(why).toBeVisible();

  // The page says so first, and leads to the question. So does the list.
  const waits = page.getByRole("list", { name: "Questions it waits on" });
  await expect(waits).toContainText("Which currency comes first?");
  await open(page, "tickets/shop/open");
  await expect(page.getByRole("listitem").filter({ hasText: "Show prices in the cart" })).toContainText("Waits for an answer");
  await page.getByRole("link", { name: "Show prices in the cart" }).click();
  await say(page, "The ticket says first what it waits on. Sam goes to the question and answers it.");
  // Before the question is on this page, the link leads to its own.
  await expect(decision).toBeVisible();
  await waits.getByRole("link", { name: "Answer" }).click();
  await expect(decision.getByRole("button", { name: /Euros/ })).toBeFocused();
  await decision.getByRole("button", { name: /Euros/ }).click();
  await expect(decision).toContainText("Decided: Euros");
  await expect(waits).toHaveCount(0);
  await expect(why).toBeHidden();
  await expect(stop).toBeVisible();
  await say(page, "The ticket is ready by itself, and whoever starts on it is told what was decided.");
  expect(JSON.stringify(await lin.use("tickets_context", { ticket }))).toContain("Decided: Euros");
  await page.screenshot({ path: "../evidence-out/ticket-decided.png" });

  await lin.use("chat_post", { conversation: `project:${project}`, text: `The rules are in document:${document}, and the first step is ticket:${ticket}.` });
  await open(page, `plans/p/${project}`);
  await say(page, "Projects are talked about too. Documents and tickets in a message show how they are now.");
  const said = page.locator(".message", { hasText: "The rules are in" });
  await expect(said.getByRole("link", { name: /How prices are made/ }).first()).toBeVisible();
  await expect(said.getByRole("link", { name: /Show prices in the cart/ }).first()).toBeVisible();
  await look(page);
  await said.getByRole("link", { name: /How prices are made/ }).first().click();
  await expect(page.getByText("Every price is kept in cents.")).toBeVisible();
  await say(page, "The question, the answer and the work stay connected.");
});
