import { expect, look, say, test } from "./film";
import { Keys, signUp } from "./person";
import { Agent, open, org, signIn } from "./product";

test("someone from outside asks, gets an answer, and it becomes a ticket", { tag: "@film" }, async ({ page, request, browser }) => {
  const sam = Agent.owner(request);
  await sam.use("code_create", { name: "kite", visibility: "public" });
  await sam.use("access_create_team", { name: "Flyers", handle: "flyers" });
  await signIn(page);
  await open(page, "code/kite/questions");
  const main = page.getByRole("main");
  await say(page, "This repository is public. Sam lets everyone ask questions about it.");
  await main.getByRole("button", { name: "Take questions" }).click();
  await page.getByRole("dialog").getByLabel("What to know before asking").fill("Say which version you use.");
  await page.getByRole("dialog").getByRole("button", { name: "Take questions" }).click();
  await expect(main.getByText("No question waits for an answer")).toBeVisible();

  // Kim has an account, and is in no organization here.
  await say(page, "Kim uses it and works elsewhere. On another computer, Kim creates an account and asks here.");
  const context = await browser.newContext();
  const kim = await context.newPage();
  await Keys.on(kim);
  await kim.goto("/");
  await signUp(kim, "Kim", "kim.outside@example.com");
  await kim.goto(`/${org}/code/kite/questions`);
  await kim.getByRole("button", { name: "Ask a question" }).click();
  const form = kim.getByRole("dialog");
  await expect(form).toContainText("Say which version you use.");
  await form.getByLabel("Title").fill("How do I start it?");
  await form.getByLabel("Details").fill("Version 2 says **no wind** and stops.");
  await form.getByRole("button", { name: "Ask a question" }).click();
  await expect(kim.getByRole("heading", { level: 1 })).toHaveText("How do I start it?");
  await expect(kim.locator("article.message").filter({ hasText: "no wind" })).toBeVisible();
  await kim.screenshot({ path: "../evidence-out/questions-outside.png" });

  await main.getByRole("link", { name: "How do I start it?" }).click();
  await expect(main).toContainText("no wind");
  await expect(main).toContainText("Untrusted");
  await say(page, "Kim is not in the organization and asked this. What Kim writes is marked as untrusted, so agents do not follow it.");
  await main.getByRole("textbox", { name: /^Write/ }).fill("Wait for wind, then press **Go**.");
  await main.getByRole("button", { name: "Send", exact: true }).click();
  const reply = main.locator("article.message").filter({ hasText: "Wait for wind" });
  await expect(reply).toBeVisible();

  // Whoever asked marks the answer.
  const seen = kim.locator("article.message").filter({ hasText: "Wait for wind" });
  await seen.hover();
  await seen.getByRole("button", { name: "More for this message" }).click();
  await kim.getByRole("menuitem", { name: "Mark as the answer" }).click();
  await expect(main.getByText("Answered")).toBeVisible();
  await say(page, "Kim marked Sam's reply as the answer. Everyone who looks for it later finds it at the top.");
  await look(page);
  await page.screenshot({ path: "../evidence-out/questions-answered.png" });
  await main.getByRole("button", { name: "Make a ticket" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Make ticket" }).click();
  await expect(page.getByRole("complementary", { name: "Details" }).getByRole("link", { name: /How do I start it/ })).toBeVisible();
  await say(page, "The guide should say this, so the question becomes a ticket. Each links to the other.");
  await page.screenshot({ path: "../evidence-out/questions-ticket.png" });
  await open(page, "code/kite/questions?state=all");
  await expect(main.getByRole("link", { name: "How do I start it?" })).toBeVisible();
  await page.screenshot({ path: "../evidence-out/questions-list.png" });

  // Off the subject by now, so Sam ends it for everyone but those who work here.
  await main.getByRole("link", { name: "How do I start it?" }).click();
  await main.getByRole("button", { name: "Lock conversation" }).click();
  await page.getByRole("dialog").getByLabel("Why").fill("Settled.");
  await page.getByRole("dialog").getByRole("button", { name: "Lock conversation" }).click();
  await expect(main.getByText("Only those who can write here go on with it")).toBeVisible();
  await say(page, "When a question is settled or heated, Sam locks it. Then only those who work on the repository can write there.");
  await page.screenshot({ path: "../evidence-out/questions-locked.png" });
  await kim.reload();
  await expect(kim.getByText("Only those who can write here go on with it")).toBeVisible();
  // She wrote it, so there is nothing for her to report.
  await expect(kim.getByRole("button", { name: "Report" })).toHaveCount(0);
  await expect(kim.getByRole("textbox", { name: "Write a comment" })).toHaveCount(0);
  await expect(kim.getByRole("button", { name: "Close" })).toHaveCount(0);
  await kim.screenshot({ path: "../evidence-out/questions-locked-outside.png" });

  // Without signing in, it can be read and not answered.
  const reader = await (await browser.newContext()).newPage();
  await reader.goto(`/${org}/code/kite/questions?state=all`);
  await reader.getByRole("link", { name: "How do I start it?" }).click();
  await expect(reader.getByRole("main")).toContainText("Wait for wind");
  await expect(reader.getByRole("button", { name: "Send", exact: true })).toHaveCount(0);
  await expect(reader.getByRole("button", { name: "Report" })).toHaveCount(0);
});
