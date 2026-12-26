import { expect, test } from "./film";
import { Code } from "./machine";
import { Agent, asSam, joinAs, open, signIn } from "./product";

// What someone finds at first, without having asked to see everything.
test.use({ full: false });

const lines = (what: string) => Array.from({ length: 30 }, (_, i) => `${what} ${i + 1}\n`).join("");

test("whoever reviews goes from one change to the next, and is told what is new since they looked", async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Astrolabes", handle: "astrolabes" });
  const nell = await Agent.join(request, "Nell of astrolabes", "astrolabes");
  const code = await Code.create(boss, "astrolabes", { "readme.txt": "Astrolabes.\n" });
  await boss.use("access_give", { place: `repo:${code.id}`, to: { member: nell.id }, level: "write" });
  await asSam(request, "code_set_rule", { repo: code.id, rule: { pattern: "main", push: "nobody", approvals: 1 }, reason: "Someone else looks at every change." });
  const by = { token: nell.token, email: "nell@example.com" };
  await signIn(page);
  const me = (await (await page.request.post("/api/v1/acme/access.me", { data: {} })).json()).output.id;
  const propose = async (branch: string, title: string, files: Record<string, string>): Promise<number> => {
    code.push(branch, files, title, undefined, by);
    const { pull } = await nell.use("pulls_create", { repo: code.id, branch, title, description: "The old one was hard to read.", unsure: {} });
    await nell.use("pulls_ask_review", { pull: pull.id, who: [{ member: me }] });
    return pull.id;
  };
  const first = await propose("dial", "Draw the dial larger", { "a.txt": lines("dial"), "b.txt": lines("shade"), "c.txt": lines("hour") });
  await propose("noon", "Mark noon in red", { "noon.txt": "red\n" });

  // Who waited longest comes first, and for how long is beside it.
  await open(page, "pulls/review?repo=astrolabes");
  const rows = page.getByRole("list", { name: "Pull requests" }).getByRole("listitem");
  await expect(rows).toHaveCount(2);
  await expect(rows.first()).toContainText("Draw the dial larger");
  await expect(rows.first().locator("time")).toBeVisible();

  // The keyboard goes from file to file, and a comment is about the file someone is at.
  await open(page, `pulls/${first}/code`);
  const file = (path: string) => page.locator(`[id="file-${path}"]`);
  await expect(file("c.txt").getByText("hour 30")).toBeVisible();
  await page.keyboard.press("j");
  await expect(file("a.txt").locator("summary")).toBeFocused();
  await page.keyboard.press("j");
  await expect(file("b.txt").locator("summary")).toBeFocused();
  await page.keyboard.press("k");
  await expect(file("a.txt").locator("summary")).toBeFocused();
  await page.keyboard.press("v");
  await expect(file("a.txt")).not.toHaveAttribute("open");
  await expect(file("b.txt").locator("summary")).toBeFocused();
  await expect(page.getByText("1 of 3 viewed")).toBeVisible();
  await page.keyboard.press("r");
  const comment = page.getByRole("dialog", { name: "Comment on lines" });
  await comment.getByLabel("First line").fill("4");
  await comment.getByLabel("Comment", { exact: false }).first().fill("Which shade is this?");
  await comment.getByRole("button", { name: "Add to your review" }).click();
  await expect(comment).toHaveCount(0);
  await expect(file("b.txt").getByText("Which shade is this?").first()).toBeVisible();

  // What they said stands on the page, and the next one that waits is one key away.
  await page.getByRole("button", { name: "Request changes" }).click();
  await expect(page.getByRole("dialog").getByText("Your 1 comment on lines goes with it.")).toBeVisible();
  await page.getByRole("dialog").getByRole("textbox").first().fill("Say which shade.");
  await page.getByRole("dialog").getByRole("button", { name: "Request changes" }).click();
  await expect(page.getByText("You asked for changes")).toBeVisible();
  await expect(page.getByRole("button", { name: "Request changes" })).toHaveCount(0);
  await expect(page.getByRole("link", { name: "Next review" })).toBeVisible();

  code.push("dial", { "b.txt": lines("shade").replace("shade 4\n", "shade of the hand\n") }, "Say which shade", undefined, by);
  await expect(page.getByText("There is something new since you asked for changes")).toBeVisible();
  await page.getByRole("link", { name: "Show only what is new" }).click();
  await expect(file("b.txt").getByText("shade of the hand")).toBeVisible();
  await expect(file("a.txt")).toHaveCount(0);
  await page.keyboard.press("p");
  await expect(page.getByRole("dialog", { name: "Approve" })).toBeVisible();
  await page.keyboard.press("Control+Enter");
  await expect(page.getByText("You approved this")).toBeVisible();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.getByRole("link", { name: "Next review" })).toBeVisible();
  await page.keyboard.press("n");
  await expect(page.getByRole("heading", { level: 1, name: "Mark noon in red" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Approve" })).toBeVisible();
});

test("someone who may only read is told that their approval does not count", async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Barometers", handle: "barometers" });
  const odd = await Agent.join(request, "Odd of barometers", "barometers");
  const code = await Code.create(boss, "barometers", { "readme.txt": "Barometers.\n" });
  await boss.use("access_give", { place: `repo:${code.id}`, to: { member: odd.id }, level: "write" });
  await asSam(request, "code_set_rule", { repo: code.id, rule: { pattern: "main", push: "nobody", approvals: 1 }, reason: "Someone else looks at every change." });
  code.push("glass", { "glass.txt": "thick\n" }, "Use thicker glass", undefined, { token: odd.token, email: "odd@example.com" });
  const { pull } = await odd.use("pulls_create", { repo: code.id, branch: "glass", title: "Use thicker glass", description: "It broke.", unsure: {} });

  await joinAs(page, request, "Ylva");
  await open(page, `pulls/${pull.id}`);
  await page.getByRole("button", { name: "Approve" }).click();
  const dialog = page.getByRole("dialog", { name: "Approve" });
  await expect(dialog).toContainText("It does not count toward the rules, because you cannot write in this repository.");
  await dialog.getByRole("button", { name: "Approve" }).click();
  await expect(page.getByText("You approved this")).toBeVisible();
  await expect(page.getByText("It does not count toward the rules, because you cannot write in this repository.")).toBeVisible();
  await expect(page.locator("#needed")).toContainText("Needs 1 more approval");
});
