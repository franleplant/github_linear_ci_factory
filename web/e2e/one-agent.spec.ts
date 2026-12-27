// Someone meets one agent among many: its name leads to its page, and there is what it is for, whom it works
// for, what it does now and what came of its work. The rest, and correcting it, is one press away (ACC-5, FAC-21, FAC-22, FAC-32).
import { devices } from "@playwright/test";
import { expect, test } from "./film";
import { Code } from "./machine";
import { member } from "./person";
import { Agent, asSam, open, org, signIn } from "./product";

test.use({ video: "off", full: false });

test("the name of an agent on its pull request leads to what it is for, what came of its work and correcting it", async ({ page, request, browser }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Lamp lighters", handle: "lamp-lighters", visibility: "organization" });
  const code = await Code.create(boss, "lanterns", { "wick.txt": "short\n" });
  const wicker = await Agent.at(request, "Wick trimmer", `repo:${code.id}`, "Trims the wicks of all lanterns.");
  const { id: ada } = await member(browser, "Ada Lumen");
  await boss.use("access_give", { place: `repo:${code.id}`, to: { member: ada }, level: "write" });
  await asSam(request, "access_set_sponsor", { agent: wicker.id, sponsor: { member: ada } });

  const propose = async (branch: string, title: string, text: string) => {
    const head = code.push(branch, { [`${branch}.txt`]: text }, title);
    const { pull } = await wicker.use("pulls_create", { repo: code.id, branch, title, description: "As it was asked.", unsure: {} });
    return { id: pull.id as number, head };
  };
  const first = await propose("north", "Trim the lanterns of the north gate", "trimmed\n");
  await boss.use("pulls_merge", { pull: first.id, head: first.head });
  const second = await propose("south", "Trim the lanterns of the south gate", "too short\n");
  await boss.use("pulls_close", { pull: second.id });
  const third = await propose("west", "Trim the lanterns of the west gate", "trimmed\n");

  // From the pull request, one press on its name.
  await signIn(page);
  await open(page, `pulls/${third.id}`);
  await page.locator(".object-header, header").getByRole("link", { name: "Wick trimmer" }).first().click();
  await expect(page).toHaveURL(new RegExp(`/agents/a/${wicker.id}$`));
  await expect(page.getByRole("heading", { level: 1, name: "Wick trimmer" })).toBeVisible();

  // Without another press: what it is for, whom it works for, what it does and what came of it.
  const main = page.getByRole("article");
  await expect(main.getByText("Trims the wicks of all lanterns.")).toBeVisible();
  await expect(main.getByRole("link", { name: "Ada Lumen" })).toBeVisible();
  await expect(main.getByText(/In the last 28 days: 1 merged/)).toBeVisible();
  const came = page.getByRole("list", { name: "What came of its work" });
  await expect(came.getByRole("listitem").filter({ hasText: "north gate" })).toContainText("Merged");
  await expect(came.getByRole("listitem").filter({ hasText: "south gate" })).toContainText("Closed");
  await expect(page.getByText("Trim the lanterns of the west gate")).toHaveCount(1);
  // What it may do and its access tokens are there, and closed.
  await expect(page.getByLabel("What they would do")).toBeHidden();
  await expect(page.getByRole("button", { name: "Create access token" })).toBeHidden();
  await page.screenshot({ path: "../evidence-out/one-agent.png" });
  await page.getByRole("heading", { name: "What it may do" }).click();
  await expect(page.getByLabel("What they would do")).toBeVisible();
  await expect(page.getByRole("list", { name: "Teams and access" })).toContainText("lanterns");

  // Corrected here, about nothing in particular that it did.
  await page.getByRole("heading", { name: "Corrections" }).click();
  await page.getByRole("button", { name: "Correct for good" }).click();
  const form = page.getByRole("dialog", { name: "Correct for good" });
  await form.getByRole("textbox").first().fill("Leave a finger's breadth of every wick.");
  await form.getByRole("button", { name: "Choose where to keep it" }).click();
  await expect(page.getByText("Leave a finger's breadth of every wick.").first()).toBeVisible();
  const { items } = await boss.use("corrections_list", { agent: wicker.id });
  expect(items.map((c: { about: string; text: string }) => [c.about, c.text])).toEqual([[`agent:${wicker.id}`, "Leave a finger's breadth of every wick."]]);

  // Its address among the members leads to the same page.
  await page.goto(`/${org}/members/m/${wicker.id}`);
  await expect(page).toHaveURL(new RegExp(`/agents/a/${wicker.id}$`));

  // On a phone the same comes first, before anyone scrolls.
  const phone = await browser.newContext({ ...devices["Pixel 7"] });
  const small = await phone.newPage();
  await signIn(small);
  await open(small, `agents/a/${wicker.id}`);
  for (const text of ["Trims the wicks of all lanterns.", "Trim the lanterns of the north gate"]) await expect(small.getByText(text)).toBeInViewport();
  await expect(small.getByRole("link", { name: "Ada Lumen" })).toBeInViewport();
  await small.screenshot({ path: "../evidence-out/one-agent-phone.png" });
  await phone.close();
});
