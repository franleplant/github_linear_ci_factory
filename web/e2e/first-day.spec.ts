// The first day of a developer who joins an organization that is already at work, from the email
// to a merged change. Nothing is looked for: each page leads to the next.
import { execFileSync } from "node:child_process";
import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, test } from "./film";
import { Code } from "./machine";
import { Keys, mail, member, signUp } from "./person";
import { Agent, open, org, signIn } from "./product";

test.use({ full: false });

test("someone new gets from the invitation to a merged change", async ({ page, request, browser }) => {
  test.setTimeout(120_000);
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { handle: "velorent", name: "Velo Rent" });
  const lead = await member(browser, "Mirabel Kolb");
  await boss.use("access_add_to_team", { team: "velorent", member: lead.id });
  const builder = await Agent.join(request, "Velo builder", "velorent");
  await boss.use("access_add_to_team", { team: "velorent", member: builder.id });
  const code = await Code.create(boss, "velo-site", { "README.md": "# Velo\n", "receipt.txt": "Your recipt\n" });
  await boss.use("access_give", { place: `repo:${code.id}`, to: { team: "velorent" }, level: "write" });
  const goal = await boss.use("projects_create", { name: "Rent a bike in a minute", teams: ["velorent"], goal: "Nobody gives up", lead: lead.id });
  await boss.use("tickets_create", { team: "velorent", title: "Spell the receipt right", project: goal.id, unrelated: true });
  const { id: channel } = await boss.use("chat_create_channel", { name: "velo-rent", purpose: "All about renting", teams: ["velorent"] });
  await boss.use("chat_post", { conversation: `channel:${channel}`, text: "The spring prices are live." });

  // Whoever invites chooses the team, and that is all they have to think of.
  await signIn(page);
  await open(page, "members");
  await page.getByRole("button", { name: "Invite someone" }).click();
  const form = page.getByRole("dialog");
  await form.getByLabel("Email address").fill("noor.velo@example.com");
  await form.getByLabel("Team", { exact: true }).selectOption("velorent");
  await form.getByRole("button", { name: "Send invitation" }).click();
  await expect(page.getByText("The invitation is sent")).toBeVisible();

  const letter = await mail("noor.velo@example.com", /invited you/);
  expect(letter.body).toContain("and to its team Velo Rent");
  const theirs = await browser.newContext({ baseURL: process.env.E2E_URL ?? "" });
  await theirs.grantPermissions(["clipboard-read", "clipboard-write"]);
  const noor = await theirs.newPage();
  await Keys.on(noor);
  await noor.goto(/http\S+\/join\/\S+/.exec(letter.body)?.[0] ?? "");
  await signUp(noor, "Noor Velo", "noor.velo@example.com");

  // The first page says where they are, and what they can begin with.
  await expect(noor.getByText(/^Welcome to /)).toBeVisible();
  await expect(noor.getByRole("link", { name: "Spell the receipt right" })).toBeVisible();
  await noor.screenshot({ path: "../evidence-out/first-day-now.png" });
  await noor.getByRole("link", { name: "Velo Rent" }).click();
  await expect(noor.getByRole("link", { name: "Rent a bike in a minute" })).toBeVisible();
  await expect(noor.getByText("Talks in")).toContainText("velo-rent");
  // People come before agents.
  const who = await noor.getByRole("list", { name: "In the team" }).getByRole("listitem").allInnerTexts();
  expect(who.findIndex((x) => x.includes("Noor Velo"))).toBeLessThan(who.findIndex((x) => x.includes("Velo builder")));
  await noor.screenshot({ path: "../evidence-out/first-day-team.png", fullPage: true });

  await noor.getByRole("link", { name: "Spell the receipt right" }).click();
  await noor.getByRole("button", { name: /^Take ticket/ }).click();
  await noor.getByRole("button", { name: "Copy the name for the branch" }).click();
  const branch = await noor.evaluate(() => navigator.clipboard.readText());
  expect(branch).toMatch(/-spell-the-receipt-right$/);
  const ticket = noor.url();

  // The code, with a token made right where Git's question is explained.
  await open(noor, "code/velo-site");
  await noor.getByRole("button", { name: "Clone" }).click();
  await noor.getByRole("button", { name: "Make an access token" }).click();
  const token = await noor.getByRole("dialog").locator(".copyable code").innerText();
  const at = mkdtempSync(join(tmpdir(), "first-day-"));
  const git = (...args: string[]) => execFileSync("sh", ["-c", 'git "$@" 2>&1', "git", ...args], { cwd: at, encoding: "utf8", env: { ...process.env, NO_PROXY: "*", no_proxy: "*", GIT_TERMINAL_PROMPT: "0" } });
  git("clone", "-q", `${(process.env.E2E_URL ?? "").replace("://", `://noor:${token}@`)}/git/${org}/velo-site.git`, ".");
  git("switch", "-qc", branch);
  writeFileSync(join(at, "receipt.txt"), "Your receipt\n");
  git("-c", "user.name=Noor Velo", "-c", "user.email=noor.velo@example.com", "commit", "-qam", "Spell receipt right");
  expect(git("push", "origin", "HEAD")).toContain("Open a pull request for");

  // The ticket knows, and the inbox has it as the next step.
  await noor.goto(ticket);
  await expect(noor.getByRole("heading", { name: "Pushed, and without a pull request" })).toBeVisible();
  // A page stays unseen until all of it is there.
  await expect(noor.locator(".page[data-settling]")).toHaveCount(0);
  await noor.screenshot({ path: "../evidence-out/first-day-pushed.png" });
  await open(noor, "home");
  await noor.getByRole("link", { name: "Spell the receipt right" }).click();
  await expect(noor.getByRole("button", { name: /^Open pull request/ })).toBeVisible();
  await noor.goto(ticket);
  await noor.getByRole("link", { name: "Open pull request" }).click();
  // The commit says what it is, and the branch says for which ticket.
  await expect(noor.getByLabel("Title")).toHaveValue("Spell receipt right");
  await expect(noor.locator(".page").getByText("Spell the receipt right")).toBeVisible();
  await noor.getByRole("button", { name: "Open pull request" }).click();
  await expect(noor.getByRole("heading", { name: "Spell receipt right" })).toBeVisible();
  await noor.getByRole("button", { name: /^Merge/ }).click();
  await noor.getByRole("alertdialog").getByRole("button", { name: /^Merge/ }).click();
  await expect(noor.getByText("Merged", { exact: true }).first()).toBeVisible();
  await noor.goto(ticket);
  await expect(noor.getByText("Done", { exact: true }).first()).toBeVisible();
  // What was said before they came is there to read, and does not count as new.
  await open(noor, "chat");
  await expect(noor.getByRole("link", { name: "velo-rent" })).toBeVisible();
  await expect(noor.getByText("The spring prices are live.")).toHaveCount(0);
  await theirs.close();
});
