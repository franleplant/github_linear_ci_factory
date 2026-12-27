// An agent changes what a person wrote. The person hears of it, sees each place, puts one back and
// keeps the other, and says that the text is right (PLAN-11, NAV-3).
import { devices } from "@playwright/test";
import { expect, test } from "./film";
import { member } from "./person";
import { Agent, asSam, open } from "./product";

const { defaultBrowserType: _, ...phone } = devices["iPhone 13"];
test.use({ ...phone, video: "off", full: false });

const text = `Whoever sends a kettle back wants to know when the money is there.

## Who can give money back

Anyone at the counter can give back up to 50 euros.

## How long it takes

A refund takes a week, because the bank needs three days.
`;

test("an agent changes what a person wrote, and the person puts one place back", async ({ page, request, browser }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Kettle counter", handle: "kettle-counter", visibility: "organization" });
  const una = await member(browser, "Una Kettle");
  await asSam(request, "access_give", { place: "team:kettle-counter", to: { member: una.id }, level: "write" });
  const helper = await Agent.join(request, "Kettle scribe", "kettle-counter");
  await page.context().addCookies(una.cookies);

  // She writes it, so she knows what it says. Nothing is asked of her.
  await open(page, "docs");
  const cookie = una.cookies.map((c) => `${c.name}=${c.value}`).join("; ");
  const made = await request.post(`/api/v1/${process.env.E2E_ORG ?? "acme"}/documents.create`, { data: { title: "Kettles that come back", team: "kettle-counter", text }, headers: { cookie } });
  const { output: doc } = await made.json();
  await open(page, `docs/d/${doc.id}`);
  const paper = page.getByRole("textbox", { name: "Text of the document" });
  await expect(paper).toContainText("up to 50 euros");
  const since = page.getByRole("region", { name: "Changed since" });
  await expect(since).toHaveCount(0);

  await open(page, "docs");
  await helper.use("documents_edit", { document: doc.id, replace: [{ find: "50 euros", with: "100 euros" }, { find: "a week, because the bank needs three days", with: "a day" }] });
  await expect(async () => {
    await open(page, "inbox");
    await expect(page.getByText("An agent changed this document of yours.").first()).toBeVisible({ timeout: 1000 });
  }).toPass();

  await open(page, `docs/d/${doc.id}`);
  await expect(since).toContainText("Kettle scribe");
  await expect(since).toContainText("changed this. You last read it");
  await since.getByRole("button", { name: "See what changed" }).tap();
  const places = since.getByRole("list", { name: "What changed" }).getByRole("listitem");
  await expect(places).toHaveCount(2);
  await expect(places.first()).toContainText("Who can give money back");
  await places.last().getByRole("button", { name: "Put this back" }).tap();
  await expect(places).toHaveCount(1);
  await expect(paper).toContainText("A refund takes a week, because the bank needs three days.");
  await expect(paper).toContainText("up to 100 euros");
  await since.getByRole("button", { name: "This is right" }).tap();
  await expect(since).toHaveCount(0);
  await expect(page.locator(".facts").getByText("Checked", { exact: true })).toBeVisible();

  // The next change shows against what she stands for, also after she read it.
  await helper.use("documents_edit", { document: doc.id, append: "Kettles without a lid are not taken back." });
  await expect(page.locator(".facts").getByText("Checked", { exact: true })).toHaveCount(0);
  await expect(since).toContainText("it was changed later");

  // What only agents wrote asks for a person.
  const theirs = await helper.use("documents_create", { title: "Notes on kettle lids", team: "kettle-counter", text: "Lids fit all kettles.\n" });
  await open(page, `docs/d/${theirs.id}`);
  await page.getByRole("button", { name: "This is right" }).tap();
  await expect(page.locator(".facts").getByText("Checked", { exact: true })).toBeVisible();
});
