// One person decides about many changes of agents in one sitting.
import { expect, test } from "./film";
import { Code } from "./machine";
import { member } from "./person";
import { Agent, asSam } from "./product";

test.use({ video: "off", full: false });

test("whoever has many reviews sees which need care, reads the small ones on one page, and approves only what was on screen", async ({ request, browser }) => {
  test.setTimeout(120_000);
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Kiosk", handle: "kiosk-sitting", visibility: "organization" });
  const code = await Code.create(boss, "sitting-kiosk", { "README.md": "The kiosk.\n", ".forge/critical": "src/till/** -- Money moves here.\n", "src/till/open.ts": "export const open = 1;\n" });
  const { id: reader, cookies } = await member(browser, "Runa Holt");
  const context = await browser.newContext({ viewport: { width: 1280, height: 720 } });
  await context.addCookies(cookies);
  const page = await context.newPage();
  await asSam(request, "access_give", { place: `repo:${code.id}`, to: { member: reader }, level: "write" });
  const writer = await Agent.at(request, "Kiosk writer", `repo:${code.id}`);
  const base = (await boss.use("code_branches", { repo: code.id })).items.find((b: { name: string }) => b.name === "main").commit;
  const push = (branch: string, files: Record<string, string>, from = base) => code.push(branch, files, "A change", from, { token: writer.token, email: "kiosk@example.com" });
  const propose = async (title: string, files: Record<string, string>): Promise<[number, string]> => {
    const branch = title.toLowerCase().replace(/[^a-z]+/g, "-");
    const head = push(branch, files);
    const { pull } = await writer.use("pulls_create", { repo: code.id, branch, title, description: "Asked for.", unsure: {} });
    await writer.use("pulls_ask_review", { pull: pull.id, who: [{ member: reader }] });
    return [pull.id, head];
  };
  const text = (n: number) => Array.from({ length: n }, (_, i) => `Line ${i + 1} of it.\n`).join("");
  await propose("Explain cups on the page", { "docs/cups.md": text(3) });
  await propose("Round the till", { "src/till/round.ts": "export const round = 2;\n" });
  await propose("Describe the shutters", { "docs/shutters.md": text(55) });
  const [plates, first] = await propose("Explain plates on the page", { "docs/plates.md": text(2) });
  await propose("Sort the shelf", { "src/shelf.ts": "export const shelf = 1;\n" });
  await propose("Sort the cellar", { "src/cellar.ts": "export const cellar = 1;\n" });
  await propose("Name the lamps", { "docs/lamps.md": text(2) });
  const state = async (title: string): Promise<string[]> => {
    const all = (await boss.use("pulls_list", { repo: code.id })).items;
    const { pull } = all.find((x: { pull: { title: string } }) => x.pull.title === title);
    return (await boss.use("pulls_get", { pull: pull.id })).reviews.map((r: { verdict: string }) => r.verdict);
  };

  await test.step("Now leads to all of them, and says how many need care", async () => {
    await page.goto("/acme/home");
    await expect(page.locator(".home-needs .row")).toHaveCount(5);
    await expect(page.getByText("1 needs a careful look")).toBeVisible();
    await page.getByRole("link", { name: "Go through all 7 changes" }).click();
    const groups = page.locator("section.grouped");
    await expect(groups.locator("h2")).toHaveText(["Look closely", "As usual", "Small and routine"]);
    await expect(groups.nth(0)).toContainText("Critical: Money moves here.");
    await expect(groups.nth(1).locator(".name")).toHaveText(["Sort the shelf", "Sort the cellar"]);
    // Those that are alike stand together. Changes in documents need no claims.
    await expect(groups.nth(2).locator(".name")).toHaveText(["Explain cups on the page", "Explain plates on the page", "Describe the shutters", "Name the lamps"]);
    await expect(groups.nth(2)).not.toContainText("No claims");
  });

  await test.step("What was not on screen to its end is not approved with the others", async () => {
    await page.getByRole("link", { name: "Review together" }).click();
    const bar = page.getByRole("region", { name: "All of these" });
    await expect(bar).toContainText("2 of 4 seen");
    // The long one begins on this screen and ends far below it.
    await expect(page.getByRole("article", { name: "Describe the shutters" })).toHaveAttribute("data-seen", "false");
    // What is new was not seen, although what was there before it was.
    push("explain-plates-on-the-page", { "docs/plates.md": text(4) }, first);
    await expect(page.getByRole("article", { name: "Explain plates on the page" }).getByText("Line 4 of it.")).toBeVisible();
    // Its lines and its place in the list are read apart. Until both are the new ones, the count can go down for a moment.
    await expect(page.getByRole("article", { name: "Explain plates on the page" })).toContainText("+4");
    await expect(bar).toContainText("2 of 4 seen");
    await bar.getByRole("button", { name: "Approve these 2" }).click();
    const asked = page.getByRole("alertdialog");
    await expect(asked.getByRole("listitem")).toHaveCount(2);
    await asked.getByRole("button", { name: "Approve these 2" }).click();
    await expect(bar).toContainText("of 2 seen");
    expect(await state("Explain cups on the page")).toEqual(["approve"]);
    expect(await state("Explain plates on the page")).toEqual(["approve"]);
    expect(await state("Describe the shutters")).toEqual([]);
    const { reviews, pull } = await boss.use("pulls_get", { pull: plates });
    expect(reviews[0].version).toBe(pull.versions);
  });

  await test.step("The rest is decided with keys, and the way goes on to what needs care", async () => {
    await page.keyboard.press("j");
    await page.keyboard.press("r");
    const form = page.getByRole("dialog");
    await form.getByRole("textbox").fill("Say which shutters.");
    await form.getByRole("button", { name: "Request changes" }).click();
    await expect(form).toBeHidden();
    await expect(page.getByRole("article", { name: "Name the lamps" })).toBeFocused();
    await page.keyboard.press("p");
    await expect(page.getByText("You decided about all of these")).toBeVisible();
    await expect(page.getByText("You approved 3. You asked for changes on 1.")).toBeVisible();
    expect(await state("Describe the shutters")).toEqual(["request_changes"]);
    await expect(page.getByRole("link", { name: "Next review" })).toContainText("3 left");
    await page.keyboard.press("n");
    await expect(page.getByRole("heading", { name: "Round the till", level: 1 })).toBeVisible();
  });

  await test.step("Whoever did not open the code is told so before they approve", async () => {
    await page.getByRole("button", { name: "Approve", exact: true }).click();
    const form = page.getByRole("dialog");
    await expect(form).toContainText("You have not opened its code.");
    await expect(form).toContainText("Critical: Money moves here.");
    await form.getByRole("link", { name: "Read its 1 file" }).click();
    await expect(page.getByText("export const round = 2;")).toBeVisible();
    await page.getByRole("button", { name: "Approve", exact: true }).click();
    await expect(form.getByRole("textbox")).toBeVisible();
    await expect(form).not.toContainText("You have not opened its code.");
    await form.getByRole("button", { name: "Approve", exact: true }).click();
    for (const title of ["Sort the shelf", "Sort the cellar"]) {
      await page.getByRole("link", { name: "Next review" }).click();
      await expect(page.getByRole("heading", { name: title, level: 1 })).toBeVisible();
      await page.getByRole("button", { name: "Approve", exact: true }).click();
      await form.getByRole("button", { name: "Approve", exact: true }).click();
    }
    await expect(page.getByText("Nothing else waits for your review.")).toBeVisible();
  });
  await context.close();
});
