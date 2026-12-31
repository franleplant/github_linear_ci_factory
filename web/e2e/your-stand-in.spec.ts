import { expect, say, test } from "./film";
import { member } from "./person";
import { Agent, open, org, signIn } from "./product";

test("a question goes to whoever can answer it", { tag: "@film" }, async ({ page, request, browser }) => {
  const boss = Agent.owner(request);
  const me = (await boss.use("access_me", {})).id;
  await boss.use("access_create_team", { name: "Lighthouse", handle: "lighthouse", visibility: "organization" }).catch(() => undefined);
  const keeper = await member(browser, "Nadia Quill");
  await boss.use("access_give", { place: "team:lighthouse", to: { member: keeper.id }, level: "write" });
  const agent = await Agent.join(request, "Lampwright", "lighthouse");
  const t = await agent.use("tickets_create", { team: "lighthouse", title: "Turn the lens" });
  const shared = { conversation: `ticket:${t.id}`, options: [{ label: "Yes" }, { label: "No" }] };
  const oil = (await agent.use("decisions_ask", { ...shared, question: "Is the lens oiled every week?", ask: [me] })).id as string;
  // What an agent asks nobody in particular goes to whoever knows its work. A person can ask the whole team.
  const hers = await browser.newContext();
  await hers.addCookies(keeper.cookies);
  const asked = await hers.request.post(`${process.env.E2E_URL}/api/v1/${org}/decisions.ask`, { data: { ...shared, question: "May the tower be painted red?" } });
  expect(asked.ok(), await asked.text()).toBe(true);
  const paint = (await asked.json()).output.id as string;
  await hers.close();

  await signIn(page);
  await open(page, `at/decision:${oil}`);
  await say(page, "Sam does not know this. Nadia does.");
  const about = page.locator(".holding");
  await expect(about).toContainText("Waits for Sam");
  await about.getByRole("button", { name: "Hand over" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("combobox", { name: "Who should answer instead" }).selectOption({ label: "Nadia Quill" });
  await dialog.getByRole("textbox", { name: "Why" }).fill("She keeps the lamp");
  await dialog.getByRole("button", { name: "Hand over" }).click();
  await expect(about).toContainText("Waits for Nadia Quill.");
  await expect(about).toContainText("She keeps the lamp");
  await expect(about.getByRole("button")).toHaveCount(0);
  await page.screenshot({ path: "../evidence-out/handed-over.png" });

  await open(page, `at/decision:${paint}`);
  await say(page, "The whole team was asked this one. Sam takes it, so that nobody else has to.");
  await expect(about).toContainText("Anyone who can write here may answer.");
  await about.getByRole("button", { name: "I will answer this" }).click();
  await expect(about).toContainText("You answer this.");
  await page.screenshot({ path: "../evidence-out/taken.png" });
  await about.getByRole("button", { name: /Give back/ }).click();
  await expect(about).toContainText("Anyone who can write here may answer.");

  await open(page, "inbox/settings");
  await say(page, "While Sam is on leave, Nadia answers everything, and decides what Sam's agents need.");
  await page.getByRole("button", { name: "Choose who answers" }).click();
  await dialog.getByRole("combobox", { name: "Who answers" }).selectOption({ label: "Nadia Quill" });
  await dialog.getByRole("button", { name: "Let them answer" }).click();
  await expect(page.getByText(/Nadia Quill answers your questions, and decides what your agents need, until/)).toBeVisible();
  await page.screenshot({ path: "../evidence-out/stand-in.png" });
  await page.getByRole("button", { name: "Answer myself again" }).click();
  await expect(page.getByRole("button", { name: "Choose who answers" })).toBeVisible();
});
