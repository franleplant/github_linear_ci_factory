import AxeBuilder from "@axe-core/playwright";
import type { Page } from "@playwright/test";
import { expect, look, say, test } from "./film";
import { Agent, open, signIn, joinAs } from "./product";

const text = (page: Page) => page.getByRole("textbox", { name: "Text of the document" });
const saved = (page: Page) => expect(page.locator(".saving")).toHaveText("Saved");

test("two people write a specification at once, and a passage becomes a ticket", { tag: "@film" }, async ({ page, request, browser }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Payments", handle: "payments" }).catch(() => undefined);
  await signIn(page);
  await open(page, "docs");
  await page.getByRole("button", { name: "New document" }).click();
  await page.getByRole("textbox", { name: "Title" }).fill("How refunds work");
  await page.getByRole("combobox", { name: "Belongs to" }).selectOption("Payments");
  await say(page, "Sam starts a specification for the payments team.");
  await page.getByRole("button", { name: "Create document" }).click();
  await expect(page.getByRole("heading", { name: "How refunds work" })).toBeVisible();
  const mine = text(page);
  await mine.click();
  await mine.pressSequentially("# Why\n\nPeople return *one thing in ten*. A refund takes **a week** today.\n\n## What we want\n\n- Refunds arrive the same day\n");
  await expect(page.locator(".paper .h1")).toHaveText("Why");
  await saved(page);
  await say(page, "It looks the way it reads while it is written. Noor has opened it too, and writes at the same time.");

  const other = await (await browser.newContext()).newPage();
  await joinAs(other, request, "Noor", "payments");
  await other.goto(page.url());
  const theirs = text(other);
  await expect(theirs).toContainText("Refunds arrive the same day");
  await theirs.getByText("A refund takes").click();
  await other.keyboard.press("End");
  await Promise.all([other.keyboard.type(" We lose customers over this.", { delay: 60 }), mine.pressSequentially("Nobody has to call us", { delay: 60 })]);
  await saved(page);
  await saved(other);
  for (const one of [mine, theirs]) {
    await expect(one).toContainText("today. We lose customers over this.");
    await expect(one).toContainText("Nobody has to call us");
  }
  await expect(page.locator(".caret")).toContainText("Noor");
  await say(page, "Both of them see each word as it comes, and where the other one is writing.");
  await page.screenshot({ path: "../evidence-out/document.png", fullPage: true });

  // On the word itself, wherever the typeface puts it in its line.
  const word = await theirs.getByText("a week").evaluate((line) => {
    const walk = document.createTreeWalker(line, NodeFilter.SHOW_TEXT);
    for (let node = walk.nextNode(); node; node = walk.nextNode()) {
      const from = node.textContent?.indexOf("week") ?? -1;
      if (from < 0) continue;
      const range = document.createRange();
      range.setStart(node, from);
      range.setEnd(node, from + 4);
      const [box, whole] = [range.getBoundingClientRect(), line.getBoundingClientRect()];
      return { x: box.x + box.width / 2 - whole.x, y: box.y + box.height / 2 - whole.y };
    }
    throw new Error("The word is not there.");
  });
  await theirs.getByText("a week").dblclick({ position: word });
  await other.getByRole("button", { name: "Comment", exact: true }).click();
  await other.getByRole("textbox", { name: "Comment" }).fill("Nine days, on average. I looked it up.");
  await other.getByRole("dialog").getByRole("button", { name: "Comment", exact: true }).click();
  await expect(page.locator(".commented")).toHaveText("week");
  await say(page, "Noor comments on one word. The comment stays on it, whatever is written around it.");
  await page.locator(".commented").click();
  await page.getByRole("button", { name: "Reply" }).click();
  await page.getByRole("textbox", { name: "Your reply" }).fill("Then this comes first.");
  await page.locator(".threads").getByRole("button", { name: "Reply" }).click();
  await expect(page.locator(".replies")).toContainText("Then this comes first.");

  await mine.getByText("Refunds arrive the same day").click({ clickCount: 3 });
  await page.getByRole("button", { name: "Make a ticket" }).click();
  await expect(page.getByRole("dialog")).toContainText("Refunds arrive the same day");
  await say(page, "Sam selects a line and makes a ticket from it.");
  await page.getByRole("button", { name: "Create ticket" }).click();
  const link = mine.getByRole("link", { name: /Refunds arrive the same day/ });
  await expect(link).toBeVisible();
  await expect(theirs.getByRole("link", { name: /Refunds arrive the same day/ })).toBeVisible();
  await say(page, "The document now shows the ticket with its current state.");
  await look(page);
  await page.screenshot({ path: "../evidence-out/document-ticket.png", fullPage: true });
  await link.click();
  await expect(page.getByRole("complementary").getByRole("link", { name: "How refunds work" })).toBeVisible();
  await say(page, "And the ticket leads back to where it was written down.");
  await page.getByRole("complementary").getByRole("link", { name: "How refunds work" }).click();
  await page.getByRole("link", { name: "History" }).click();
  await expect(page.getByRole("navigation", { name: "Versions" }).getByRole("link")).not.toHaveCount(0);
  await say(page, "The history says who wrote what, and goes back to any version.");
  await page.screenshot({ path: "../evidence-out/document-history.png", fullPage: true });
  await look(page);
});

test("words typed without a connection are kept and saved once it is back", async ({ page, request, context }) => {
  const boss = Agent.owner(request);
  const doc = await boss.use("documents_create", { title: "Notes from the train", team: "payments", text: "First line 😀\n" });
  await signIn(page);
  await open(page, `docs/d/${doc.id}`);
  await text(page).getByText("First line").click();
  await page.keyboard.press("Control+End");
  await context.setOffline(true);
  await page.keyboard.type("Written in a tunnel");
  await expect(page.locator(".saving")).toHaveText("Kept here until the connection is back");
  // Meanwhile an agent adds to it through MCP.
  await boss.use("documents_edit", { document: doc.id, replace: [{ find: "First line", with: "The first line" }] });
  await context.setOffline(false);
  await saved(page);
  await expect(text(page)).toContainText("The first line 😀");
  const { document } = await boss.use("documents_get", { document: doc.id });
  expect(document.text).toBe("The first line 😀\nWritten in a tunnel");
});

test("what is refused stays on screen, to be copied", async ({ page, request }) => {
  const boss = Agent.owner(request);
  const doc = await boss.use("documents_create", { title: "Old plan", team: "payments", text: "Old\n\n| Who | What |\n|---|---|\n| Noor | Prices |\n\n- [ ] Ask Bo\n- [x] Call\n\nSee #zzzzz\n" });
  await signIn(page);
  await open(page, `docs/d/${doc.id}`);
  await expect(page.getByRole("cell", { name: "Prices" })).toBeVisible();
  await page.locator(".paper").getByRole("checkbox").first().check();
  await saved(page);
  expect((await boss.use("documents_get", { document: doc.id })).document.text).toContain("- [x] Ask Bo");
  await page.route("**/documents.type", (route) => route.fulfill({ status: 409, json: { code: "conflict", message: "This document is put away. Bring it back first." } }));
  await text(page).getByText("Old").click();
  await page.keyboard.type("Very ");
  await expect(page.getByText("Your last words are only here")).toBeVisible();
  await expect(text(page)).toContainText("Very");
});

test("a document can be read before it can be written in", async ({ page, request }) => {
  const boss = Agent.owner(request);
  const doc = await boss.use("documents_create", { title: "Read me on a train", team: "payments", text: "# Why\n\nBecause of tunnels.\n" });
  await signIn(page);
  // The part of the program that edits is large, and here it comes only when asked to.
  let arrive = () => {};
  const asked = new Promise<void>((done) => {
    arrive = done;
  });
  await page.route("**/assets/Editor-*.js", async (route) => {
    await asked;
    await route.continue();
  });
  await open(page, `docs/d/${doc.id}`);
  await expect(page.getByText("Because of tunnels.")).toBeVisible();
  await expect(text(page)).toHaveCount(0);
  const { violations } = await new AxeBuilder({ page }).analyze();
  expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.html).join(" ")}`)).toEqual([]);
  arrive();
  await expect(text(page)).toContainText("Because of tunnels.");
});
