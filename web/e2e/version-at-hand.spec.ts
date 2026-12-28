// Whoever publishes a version sees what waits for it, looks at what is critical, and publishes notes that
// its users understand. Afterwards a ticket says which version has it (CODE-12, PLAN-17).
import { expect, test } from "./film";
import { Code } from "./machine";
import { member } from "./person";
import { Agent, asSam, org } from "./product";

test.use({ video: "off", full: false });

test("whoever publishes a version sees what waits for it, and a repair of an old one is not the latest", async ({ browser, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Lantern", handle: "lamplight", visibility: "organization" });
  const code = await Code.create(boss, "lantern-app", { "README.md": "# Lantern\n", "pay.ts": "export const fee = 0;\n", ".forge/critical": "pay.ts -- Money goes through here\n" });
  const place = `repo:${code.id}`;
  const greta = await member(browser, "Greta Lantern");
  await asSam(request, "access_give", { place, to: { member: greta.id }, level: "write" });
  await asSam(request, "access_give", { place: "team:lamplight", to: { member: greta.id }, level: "write" });
  const helper = await Agent.at(request, "Lantern helper", place);
  let n = 0;
  const land = async (title: string, files: Record<string, string>, closes: string[] = []): Promise<number> => {
    const { commit } = (await boss.use("code_branches", { repo: code.id })).items.find((b: { name: string }) => b.name === "main");
    code.fetch();
    const head = code.push(`lantern-${++n}`, files, title, commit, { token: helper.token, email: "lantern@example.com" });
    const { pull } = await helper.use("pulls_create", { repo: code.id, branch: `lantern-${n}`, title, description: "As it was asked.", unsure: {} });
    if (closes.length > 0) await boss.use("pulls_edit", { pull: pull.id, closes });
    await boss.use("pulls_merge", { pull: pull.id, head });
    return pull.id;
  };
  await land("Light the lantern", { "light.ts": "1\n" });
  const first = await boss.use("code_create_release", { repo: code.id, tag: "v1.0.0", title: "Light", at: "main" });
  await land("A new lamp", { "lamp.ts": "1\n" });
  await boss.use("code_create_release", { repo: code.id, tag: "v2.0.0", title: "A new lamp", at: "main" });
  code.fetch();
  code.push("lantern-old", { "wick.ts": "1\n" }, "Trim the wick", first.commit);
  await boss.use("code_create_release", { repo: code.id, tag: "v1.0.1", title: "For the old lamp", at: "lantern-old" });

  const wish = await boss.use("tickets_create", { team: "lamplight", title: "Dim the lantern", unrelated: true });
  const { id: customer } = await boss.use("customers_save", { name: "Harbour Lights", email: "harbour@lights.example" });
  await boss.use("customers_ask", { customer, text: "It is too bright.", matters: "blocking", said_in: "elsewhere", about: [`ticket:${wish.id}`] });
  await land("feat: dim the lantern in three steps", { "dim.ts": "1\n" }, [wish.id]);
  await land("refactor(lamp): split the reducer", { "reducer.ts": "1\n" });
  await land("Take a fee for oil", { "pay.ts": "export const fee = 1;\n" });
  const news = async (): Promise<number> => (await boss.use("customers_get", { customer })).news.length;
  expect(await news()).toBe(0);

  const context = await browser.newContext({ viewport: { width: 390, height: 844 } });
  await context.addCookies(greta.cookies);
  const page = await context.newPage();
  await page.goto(`/${org}/tickets/t/${wish.id}`);
  await expect(page.getByText("Waits for the next release")).toBeVisible();

  await page.goto(`/${org}/code/lantern-app/releases`);
  await expect(page.getByRole("heading", { name: "A new lamp Latest" })).toBeVisible();
  await expect(page.getByRole("heading", { name: "For the old lamp", exact: true })).toBeVisible();
  const waits = page.locator("details").filter({ has: page.getByRole("heading", { name: "3 changes wait for a release" }) });
  await expect(waits).toContainText("1 touches critical code");
  await waits.locator("summary").first().click();
  // What needs a look comes first.
  await expect(waits.getByRole("list", { name: "Changes" }).getByRole("listitem").first()).toContainText("Money goes through here");
  await expect(waits.getByText("1 change behind the scenes")).toBeVisible();

  await page.getByRole("button", { name: "New release" }).click();
  const form = page.getByRole("dialog");
  await expect(form.getByRole("textbox", { name: "Tag" })).toHaveValue("v2.1.0");
  const notes = form.getByRole("textbox", { name: "Notes" });
  await expect(notes).toHaveValue(/^## What is new\n\n- Dim the lantern in three steps .*\n- Take a fee for oil .*\n\nAlso one change behind the scenes\.\n$/);
  await expect(form.getByRole("heading", { name: "Look closely first" })).toBeVisible();
  // From another branch, what nobody touched is written again, and what someone wrote stays.
  await form.getByRole("textbox", { name: "Title" }).fill("Softer light");
  await form.locator("summary").filter({ hasText: "Where from" }).click();
  await form.getByRole("textbox", { name: "Branch or commit" }).fill("lantern-old");
  await form.getByRole("textbox", { name: "Title" }).focus();
  await expect(form.getByText("This has what changed since v1.0.1.")).toBeVisible();
  await expect(form.getByRole("textbox", { name: "Title" })).toHaveValue("Softer light");
  await form.getByRole("textbox", { name: "Branch or commit" }).fill("main");
  await form.getByRole("textbox", { name: "Title" }).focus();
  await expect(form.getByRole("textbox", { name: "Tag" })).toHaveValue("v2.1.0");
  await form.getByRole("button", { name: "Publish" }).click();

  await expect(page.getByRole("heading", { name: "Softer light Latest" })).toBeVisible();
  await expect(page.getByText("wait for a release")).toHaveCount(0);
  // The notes say each title once, and lead to the change.
  await expect(page.locator(".said li").first()).toHaveText(/^Dim the lantern in three steps \(\s*\d+/);
  await expect(page.locator(".said li").first().locator(".unseen")).toHaveText(/dim the lantern in three steps/);
  expect(await news()).toBe(1);
  await page.goto(`/${org}/tickets/t/${wish.id}`);
  await page.getByText("Released in").getByRole("link", { name: "v2.1.0" }).click();
  await expect(page.getByRole("heading", { name: "Softer light Latest" })).toBeVisible();
  await context.close();
});
