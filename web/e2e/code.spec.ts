import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { Page } from "@playwright/test";
import { expect, look, say, test } from "./film";
import { Project } from "./git";
import { Keys, member, signUp } from "./person";
import { Agent, goTo, inPerson, open, org, signIn } from "./product";

const pay = (tries: number) => `//! Payments, and what happens when one fails.

use std::time::Duration;

/// How long to wait before trying again.
const WAIT: Duration = Duration::from_secs(${tries > 1 ? 2 : 1});

pub enum Outcome {
    Paid { receipt: String },
    Declined,
}

pub fn pay(card: &Card, cents: u64) -> Outcome {
${tries > 1 ? `    for _ in 0..${tries} {\n        match charge(card, cents) {\n            Ok(receipt) => return Outcome::Paid { receipt },\n            Err(e) if e.is_timeout() => std::thread::sleep(WAIT),\n            Err(_) => break,\n        }\n    }\n    Outcome::Declined` : "    match charge(card, cents) {\n        Ok(receipt) => Outcome::Paid { receipt },\n        Err(_) => Outcome::Declined,\n    }"}
}
`;
const readme = `# Payments

Takes card payments. See [how a payment runs](src/pay.rs) and the [guide](docs/guide.md).

\`\`\`mermaid
flowchart LR
  Card --> Charge --> Paid
  Charge -- timeout --> Charge
  Charge -- refused --> Declined
\`\`\`

\`\`\`rust
let outcome = pay(&card, 1999);
\`\`\`
`;
const shot = (page: Page, name: string) => page.screenshot({ path: `../evidence-out/code-${name}.png` });

test("a project is pushed with git, then read, explained and compared on screen", { tag: "@film" }, async ({ page }) => {
  await signIn(page);
  await say(page, "Sam makes a repository for the team's payments code.");
  await goTo(page, "Code");
  await page.getByRole("button", { name: "New repository" }).click();
  await page.getByRole("textbox", { name: "Name" }).fill("payments");
  await page.getByRole("textbox", { name: "Description" }).fill("Takes card payments");
  await look(page);
  await page.getByRole("button", { name: "Create repository" }).click();
  await expect(page.getByText("Nothing has been pushed yet")).toBeVisible();
  await look(page);

  await say(page, "Sam pushes the project with the ordinary git program. The page follows by itself.");
  // The page is not touched: what git pushes shows up by itself.
  const project = new Project("payments");
  const png = Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAgAAAAICAIAAABLbSncAAAAFklEQVR4nGNgYPj/n4GBgYGBiQEKBgAfQAICd3cXtQAAAABJRU5ErkJggg==", "base64");
  project.commit("Take card payments", { "README.md": readme, "src/pay.rs": pay(1), "docs/guide.md": "# Guide\n\nBack to the [start](../README.md).\n", "logo.png": png });
  project.commit("Ignore build output", { ".gitignore": "target/\n" });
  project.git("tag", "-a", "v1.0", "-m", "First version");
  project.git("push", "-q", "origin", "main", "v1.0");
  await expect(page.getByRole("link", { name: "src", exact: true })).toBeVisible();
  await expect(page.locator(".diagram svg")).toBeVisible();
  await look(page);
  await shot(page, "files");

  await say(page, "The introduction is shown as a page, with its diagram. Its links lead to the code.");
  await page.getByRole("link", { name: "how a payment runs" }).click();
  await expect(page.locator("#L6")).toContainText("const WAIT");
  await expect(page.locator("#L6 span[style]").first()).toBeVisible();
  await say(page, "Sam marks a few lines. The address now points at exactly these.");
  await page.locator("#L13 .code-number").click();
  await page.locator("#L18 .code-number").click({ modifiers: ["Shift"] });
  await expect(page.getByText("Lines 13 to 18 are marked")).toBeVisible();
  await expect(page).toHaveURL(/#L13-L18$/);
  await expect(page.getByRole("region", { name: "Why these lines are here" }).getByRole("link", { name: "Take card payments" })).toBeVisible();
  await shot(page, "why");
  await look(page);

  await say(page, "Then Sam pushes a branch that tries a payment again when it times out.");
  // A branch with a change, and what it changes.
  project.git("checkout", "-q", "-b", "retry");
  project.commit("Try again when a payment times out", { "src/pay.rs": pay(3) });
  project.git("push", "-q", "origin", "retry");
  await page.getByRole("link", { name: "Branches" }).click();
  await expect(page.getByRole("link", { name: "retry" })).toBeVisible();
  await say(page, "Comparing shows what the branch adds to main.");
  await page.locator(".row", { hasText: "retry" }).getByRole("button", { name: "What to do with retry" }).click();
  await page.getByRole("menuitem", { name: "Compare" }).click();
  await expect(page.getByText("1 commit is only on retry.")).toBeVisible();
  await expect(page.getByRole("link", { name: "Open pull request" })).toHaveAttribute("href", /\/pulls\/new\?repo=payments&branch=retry$/);
  await expect(page.locator('[data-change="added"]').first()).toBeVisible();
  await look(page);
  await shot(page, "compare");

  await page.getByRole("link", { name: "Try again when a payment times out" }).click();
  await expect(page.getByRole("heading", { name: "Try again when a payment times out" })).toBeVisible();
  await look(page);
  await say(page, "Every line can say which commit wrote it, and why.");
  await page.getByRole("link", { name: "Browse files" }).click();
  await expect(page.getByRole("button", { name: "Find a file" })).toBeVisible();
  await page.keyboard.press("t");
  await page.getByRole("textbox", { name: "Find a file" }).fill("pay.rs");
  await look(page);
  await page.keyboard.press("Enter");
  await page.getByRole("link", { name: "Who wrote this" }).click();
  await expect(page.locator(".code-beside", { hasText: "Try again when a payment times out" }).first()).toBeVisible();
  await expect(page.locator(".code-beside", { hasText: "Take card payments" }).first()).toBeVisible();
  await look(page);
  await shot(page, "authors");
  await page.locator(".code-beside", { hasText: "Take card payments" }).first().getByRole("link").click();
  await expect(page.getByRole("heading", { name: "Take card payments" })).toBeVisible();
  await look(page);
});

test("a rule keeps an unchecked change off the main branch, and other branches show notebooks, pictures and moved files", async ({ page }) => {
  await signIn(page);
  await open(page, "code/payments/rules");
  await expect(page.getByText("Everyone who can write can push to every branch.")).toBeVisible();
  await page.getByRole("button", { name: "Add a rule" }).click();
  await page.getByRole("combobox", { name: "Who can push directly" }).selectOption({ label: "Everyone who can write" });
  await page.getByRole("textbox", { name: "Checks that have to pass" }).fill("test");
  await look(page);
  await page.getByLabel("Why", { exact: true }).fill("So that main always works");
  await page.getByRole("button", { name: "Save rule" }).click();
  await expect(page.getByText("These checks have to pass on exactly what goes in: test.")).toBeVisible();
  await look(page);
  await shot(page, "rules");
  await page.getByRole("button", { name: "Add a rule" }).click();
  await page.getByRole("textbox", { name: "Branches" }).fill("release/*");
  await page.getByRole("combobox", { name: "Evidence", exact: true }).selectOption({ label: "Tested" });
  await page.getByRole("checkbox", { name: "Critical code" }).check();
  await page.getByRole("checkbox", { name: "Stored data" }).check();
  await look(page);
  await shot(page, "rule-evidence");
  await page.getByLabel("Why", { exact: true }).fill("So that main always works");
  await page.getByRole("button", { name: "Save rule" }).click();
  await expect(page.getByText("Changes that touch critical code and stored data need evidence of this strength or more: Tested.")).toBeVisible();

  const project = new Project("payments");
  project.git("fetch", "-q", "origin");
  project.git("reset", "-q", "--hard", "origin/main");
  project.commit("Skip the tests", { "src/pay.rs": "// oops\n" });
  expect(() => project.git("push", "-q", "origin", "main")).toThrow(/These checks have not passed on exactly this version: test/);
  await page.getByRole("link", { name: "Commits" }).click();
  await expect(page.getByRole("link", { name: "Ignore build output" })).toBeVisible();
  await expect(page.getByText("Skip the tests")).toBeHidden();
  await look(page);

  // The same push to a branch that no rule covers goes through, with a file that moved.
  project.git("checkout", "-q", "-b", "notes");
  project.git("mv", "docs/guide.md", "docs/start.md");
  const cells = [
    { cell_type: "markdown", source: ["## Fees\n", "By size of payment."] },
    { cell_type: "code", execution_count: 1, source: ["fee(1999)"], outputs: [{ output_type: "execute_result", data: { "text/plain": ["58 cents"] } }] },
  ];
  project.commit("Explain the fees", { "docs/fees.ipynb": JSON.stringify({ cells, metadata: { language_info: { name: "python" } }, nbformat: 4, nbformat_minor: 5 }) });
  project.git("push", "-q", "origin", "notes");
  await open(page, "code/payments/files/docs/fees.ipynb?at=notes");
  await expect(page.getByRole("heading", { name: "Fees", exact: true })).toBeVisible();
  await expect(page.getByText("58 cents")).toBeVisible();
  await open(page, "code/payments/files/logo.png?at=notes");
  await expect.poll(() => page.locator(".picture img").evaluate((i: HTMLImageElement) => i.naturalWidth)).toBe(8);
  await open(page, "code/payments/commits/docs/start.md?at=notes");
  await expect(page.getByRole("link", { name: "Explain the fees" })).toBeVisible();
  await page.getByRole("link", { name: "docs/guide.md" }).click();
  await expect(page.getByRole("link", { name: "Take card payments" })).toBeVisible();

  await page.emulateMedia({ colorScheme: "dark" });
  await open(page, "code/payments/files/src/pay.rs");
  await expect(page.locator("#L6 span[style]").first()).toBeVisible();
  await shot(page, "dark");
  await page.setViewportSize({ width: 390, height: 800 });
  await open(page, "code/payments");
  await expect(page.getByRole("link", { name: "src", exact: true })).toBeVisible();
  await shot(page, "phone");
});

test("files are changed on screen, and each change is a signed commit", { tag: "@film" }, async ({ page }) => {
  await signIn(page);
  await open(page, "code");
  await page.getByRole("button", { name: "New repository" }).click();
  await page.getByRole("textbox", { name: "Name" }).fill("handbook");
  await page.getByRole("button", { name: "Create repository" }).click();
  await expect(page.getByText("Nothing has been pushed yet")).toBeVisible();
  const book = new Project("handbook");
  book.commit("Start the handbook", { "README.md": "# Handbook\n\nHow we work.\n", "docs/leave.md": "# Time off\n\nAsk Sam.\n", "src/days.py": "def days(years):\n    return 20 + years\n" });
  book.git("push", "-q", "origin", "main");

  await say(page, "Someone spots a mistake and fixes it here, without a copy of the project.");
  await page.getByRole("link", { name: "src", exact: true }).click();
  await page.getByRole("link", { name: "days.py" }).click();
  await expect(page.getByRole("link", { name: "Edit", exact: true })).toBeVisible();
  await look(page);
  await page.keyboard.press("e");
  const text = page.getByRole("textbox", { name: "Text of days.py" });
  await expect(text).toContainText("return 20 + years");
  await expect(page.getByText("Nothing is changed yet.")).toBeVisible();
  await text.click();
  await page.keyboard.press("ControlOrMeta+End");
  await page.keyboard.press("ArrowUp");
  await page.keyboard.press("End");
  await page.keyboard.type(" // 2");
  await look(page);
  await shot(page, "edit");

  await say(page, "What was typed survives closing the page.");
  await page.reload();
  await expect(page.getByText("This is what you typed here before and did not save.")).toBeVisible();
  await expect(text).toContainText("20 + years // 2");
  await page.getByRole("textbox", { name: "Why" }).fill("One more day for every two years, as agreed.");
  await look(page);
  await page.getByRole("button", { name: "Save as a commit" }).click();
  await expect(page.locator("#L2")).toContainText("return 20 + years // 2");
  await look(page);

  await say(page, "The commit names who made the change, and Plumbline has signed it.");
  await page.getByRole("link", { name: "Commits" }).click();
  await page.getByRole("link", { name: "Change days.py" }).click();
  await expect(page.getByText("Made here and signed by Plumbline")).toBeVisible();
  await expect(page.getByText("One more day for every two years")).toBeVisible();
  await look(page);
  await shot(page, "signed");

  await say(page, "Rules can protect the main branch. Then a change goes on a branch of its own.");
  await page.getByRole("link", { name: "handbook" }).first().click();
  await page.getByRole("link", { name: "Rules" }).click();
  await page.getByRole("button", { name: "Add a rule" }).click();
  await look(page);
  await page.getByLabel("Why", { exact: true }).fill("So that main always works");
  await page.getByRole("button", { name: "Save rule" }).click();
  await expect(page.getByText("Changes come in only through pull requests.")).toBeVisible();
  await page.getByRole("link", { name: "Files" }).click();
  await page.getByRole("link", { name: "docs", exact: true }).click();
  await page.getByRole("link", { name: "leave.md" }).click();
  await page.getByRole("link", { name: "Edit", exact: true }).click();
  await page.getByRole("textbox", { name: "Path" }).fill("docs/time-off.md");
  await expect(page.getByRole("textbox", { name: "Branch" })).toHaveValue("move-leave-md");
  await look(page);
  await page.getByRole("button", { name: "Save as a commit" }).click();
  await say(page, "From there it is proposed as a pull request, which starts from what was just said.");
  await expect(page.getByText("Brings 1 commit, which changes 1 file.")).toBeVisible();
  await expect(page.getByRole("textbox", { name: "Title" })).toHaveValue("Move leave.md");
  await page.getByRole("textbox", { name: "What was asked, and what this changes" }).fill("People look for time off, not for leave.");
  await look(page);
  await page.getByRole("button", { name: "Open pull request" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Move leave.md" })).toBeVisible();
  await look(page);
  await shot(page, "proposed");

  await say(page, "New files are added the same way, and can be looked at as a page while they are written.");
  await open(page, "code/handbook/add/docs?at=move-leave-md");
  await page.getByRole("textbox", { name: "Path" }).fill("docs/welcome.md");
  const fresh = page.getByRole("textbox", { name: "Text of welcome.md" });
  await fresh.click();
  await page.keyboard.type("# Welcome\n\nStart with **time off**.");
  await page.getByRole("button", { name: "As a page" }).click();
  await expect(page.getByRole("heading", { name: "Welcome" })).toBeVisible();
  await look(page);
  await page.getByRole("button", { name: "Save as a commit" }).click();
  await expect(page.getByRole("heading", { name: "Welcome", exact: true })).toBeVisible();

  await page.getByRole("button", { name: "More" }).click();
  await page.getByRole("menuitem", { name: "Delete this file" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Save as a commit" }).click();
  await expect(page.getByRole("link", { name: "time-off.md" })).toBeVisible();
  await expect(page.getByRole("link", { name: "welcome.md" })).toBeHidden();

  // Files from this computer.
  await page.locator('input[type="file"]').setInputFiles([{ name: "logo.svg", mimeType: "image/svg+xml", buffer: Buffer.from("<svg/>") }]);
  await page.getByRole("dialog").getByRole("button", { name: "Save as a commit" }).click();
  await expect(page.getByRole("link", { name: "logo.svg", exact: true })).toBeVisible();
  book.git("pull", "-q", "origin", "move-leave-md");
  expect(book.git("ls-files")).toBe("README.md\ndocs/logo.svg\ndocs/time-off.md\nsrc/days.py");
});

test("commits signed with a key that someone added are theirs", async ({ page }) => {
  const project = new Project("payments");
  const key = join(mkdtempSync(join(tmpdir(), "key-")), "key");
  execFileSync("ssh-keygen", ["-q", "-N", "", "-t", "ed25519", "-f", key]);
  project.git("fetch", "-q", "origin");
  project.git("checkout", "-q", "-b", "signed", "origin/retry");
  for (const [k, v] of [["gpg.format", "ssh"], ["user.signingkey", key], ["commit.gpgsign", "true"]] as const) project.git("config", k, v);
  const commit = project.commit("Explain the wait", { "docs/wait.md": "Two seconds.\n" });
  project.git("push", "-q", "origin", "signed");

  await signIn(page);
  await open(page, `code/payments/commit/${commit}`);
  await expect(page.getByText("Signed with a key that nobody here has added")).toBeVisible();
  await open(page, "code/~keys");
  await page.getByRole("button", { name: "Add key" }).click();
  await page.getByRole("textbox", { name: "Name" }).fill("Work laptop");
  await page.getByRole("textbox", { name: "Public key" }).fill(readFileSync(`${key}.pub`, "utf8"));
  await page.getByRole("dialog").getByRole("button", { name: "Add key" }).click();
  await expect(page.getByText("Work laptop")).toBeVisible();
  await shot(page, "keys");
  await open(page, `code/payments/commit/${commit}`);
  await expect(page.getByText("Signed by")).toContainText("Sam");
});

test("a rule says who can go past it and how reviews count, and changing one part keeps the rest", async ({ page, request }) => {
  await Agent.owner(request).use("access_add_member", { name: "Harbour scanner", kind: "agent" });
  await signIn(page);
  await open(page, "code");
  await page.getByRole("button", { name: "New repository" }).click();
  await page.getByRole("textbox", { name: "Name" }).fill("harbour");
  await page.getByRole("button", { name: "Create repository" }).click();
  await expect(page.getByText("Nothing has been pushed yet")).toBeVisible();
  await page.getByRole("link", { name: "Rules" }).click();
  await page.getByRole("button", { name: "Add a rule" }).click();
  await page.getByRole("combobox", { name: "Who can push directly" }).selectOption({ label: "Only those chosen here" });
  await page.getByRole("combobox", { name: "Can push directly", exact: true }).fill("Sam");
  await page.getByRole("option", { name: "Sam" }).click();
  await page.getByRole("combobox", { name: "Approvals by agents" }).selectOption({ label: "Count for some files" });
  await page.getByRole("textbox", { name: "Files that agents can approve" }).fill("docs/**");
  await page.getByRole("combobox", { name: "Checks that another service reports" }).fill("Harbour scanner");
  await page.getByRole("option", { name: "Harbour scanner" }).click();
  await page.getByRole("textbox", { name: "Check that Harbour scanner (agent) reports" }).fill("licenses");
  await page.getByRole("checkbox", { name: "Conversations that people started have to be resolved" }).check();
  await page.getByRole("combobox", { name: "How pull requests go in" }).selectOption({ label: "One commit with everything" });
  await page.getByRole("combobox", { name: "Can merge without approvals or evidence" }).fill("Sam");
  await page.getByRole("option", { name: "Sam" }).click();
  await page.getByLabel("Why", { exact: true }).fill("So that main always works");
  await page.getByRole("button", { name: "Save rule" }).click();
  const parts = [
    "Only Sam can push directly.",
    "licenses has to pass as Harbour scanner (agent) reports it, on exactly what goes in. Nobody can skip it.",
    "Approvals by agents count for changes that touch nothing but docs/**.",
    "Conversations that people started have to be resolved.",
    "How pull requests go in: One commit with everything.",
    "Sam can merge without the approvals or evidence, giving a reason that is recorded.",
  ];
  for (const part of parts) await expect(page.getByText(part)).toBeVisible();

  await page.getByRole("button", { name: "Change", exact: true }).click();
  await page.getByRole("spinbutton", { name: "Approvals optional", exact: true }).fill("2");
  await shot(page, "rule-form");
  await page.getByLabel("Why", { exact: true }).fill("So that main always works");
  await page.getByRole("button", { name: "Save rule" }).click();
  await expect(page.getByText("2 approvals are needed.")).toBeVisible();
  for (const part of parts) await expect(page.getByText(part)).toBeVisible();

  await page.getByRole("button", { name: "Change", exact: true }).click();
  await page.getByRole("button", { name: "Take out Sam" }).last().click();
  await page.getByLabel("Why", { exact: true }).fill("So that main always works");
  await page.getByRole("button", { name: "Save rule" }).click();
  await expect(page.getByText("Sam can merge without")).toHaveCount(0);
  await expect(page.getByText("Only Sam can push directly.")).toBeVisible();
});

test("changing a rule twice in a row works also where reading the page again takes long", async ({ page }) => {
  await signIn(page);
  await open(page, "code");
  await page.getByRole("button", { name: "New repository" }).click();
  await page.getByRole("textbox", { name: "Name" }).fill("jetty");
  await page.getByRole("button", { name: "Create repository" }).click();
  await expect(page.getByText("Nothing has been pushed yet")).toBeVisible();
  await page.getByRole("link", { name: "Rules" }).click();
  const save = async (approvals: string) => {
    await page.getByRole("spinbutton", { name: "Approvals optional", exact: true }).fill(approvals);
    await page.getByLabel("Why", { exact: true }).fill("Two pairs of eyes");
    await page.getByRole("button", { name: "Save rule" }).click();
    await expect(page.getByText(`${approvals} approvals are needed.`)).toBeVisible();
  };
  await page.getByRole("button", { name: "Add a rule" }).click();
  await save("2");
  // The server sends what changed at once, and the page's own questions are answered later.
  await page.route(/\/api\/v1\/[^/]+\/(?!code\.set_rule)[\w.]+$/, async (r) => {
    await new Promise((done) => setTimeout(done, 600));
    await r.continue();
  });
  for (const approvals of ["3", "4", "5"]) {
    await page.getByRole("button", { name: "Change", exact: true }).click();
    await save(approvals);
  }
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("a rule is tried first, shows what it would have refused, and then holds", { tag: "@film" }, async ({ page }) => {
  await signIn(page);
  await open(page, "code");
  await page.getByRole("button", { name: "New repository" }).click();
  await page.getByRole("textbox", { name: "Name" }).fill("ferry");
  await page.getByRole("button", { name: "Create repository" }).click();
  await expect(page.getByText("Nothing has been pushed yet")).toBeVisible();
  const ferry = new Project("ferry");
  ferry.commit("Start the timetable", { "times.md": "# Ferry\n\n- 8:00\n" });
  ferry.git("push", "-q", "origin", "main");

  await say(page, "The team wants a check to pass before anything reaches the main branch. First it tries the rule.");
  await open(page, "code/ferry/rules");
  await page.getByRole("button", { name: "Add a rule" }).click();
  await page.getByRole("textbox", { name: "Branches" }).fill("main");
  await page.getByRole("combobox", { name: "Who can push directly" }).selectOption({ label: "Everyone who can write" });
  await page.getByRole("textbox", { name: "Checks that have to pass" }).fill("test");
  await page.getByRole("checkbox", { name: "Only report" }).check();
  await page.getByLabel("Why", { exact: true }).fill("A wrong time leaves people on the quay");
  await look(page);
  await page.getByRole("button", { name: "Save rule" }).click();
  await expect(page.getByText("It would have refused nothing so far.")).toBeVisible();
  await look(page);

  await say(page, "Work goes on as before. The page keeps what the rule would have refused, and why.");
  const second = ferry.commit("Add a ferry at noon", { "times.md": "# Ferry\n\n- 8:00\n- 12:00\n" });
  ferry.git("push", "-q", "origin", "main");
  await expect(page.getByText("It would have refused 1 change so far.")).toBeVisible();
  await expect(page.getByText("These checks had not passed: test.")).toBeVisible();
  await expect(page.getByRole("link", { name: second.slice(0, 7) })).toBeVisible();
  await look(page);
  await shot(page, "rule-on-trial");

  await say(page, "Now they turn it on. The same push is refused, and git says what to do.");
  await page.getByRole("button", { name: "Change", exact: true }).click();
  await page.getByRole("checkbox", { name: "Only report" }).uncheck();
  await page.getByLabel("Why", { exact: true }).fill("It only stops what it should");
  await look(page);
  await page.getByRole("button", { name: "Save rule" }).click();
  await expect(page.getByText("Only reports")).toHaveCount(0);
  await expect(page.getByText("so far.")).toHaveCount(0);
  ferry.commit("Add a late ferry", { "times.md": "# Ferry\n\n- 8:00\n- 12:00\n- 23:00\n" });
  expect(() => ferry.git("push", "-q", "origin", "main")).toThrow(/These checks have not passed on exactly this version: test/);
  await look(page);
});

test("critical code is marked with the reason, and a rule asks more of changes to it", { tag: "@film" }, async ({ page }) => {
  await signIn(page);
  await open(page, "code");
  await page.getByRole("button", { name: "New repository" }).click();
  await page.getByRole("textbox", { name: "Name" }).fill("wallet");
  await page.getByRole("button", { name: "Create repository" }).click();
  await expect(page.getByText("Nothing has been pushed yet")).toBeVisible();
  const wallet = new Project("wallet");
  wallet.commit("Start the wallet", { "README.md": "# Wallet\n", "src/pay.rs": pay(3), ".forge/owners": "* @sam\n" });
  wallet.git("push", "-q", "origin", "main");

  await say(page, "Some code matters more than the rest. The team says which, and why, in a file.");
  await page.getByRole("link", { name: "Rules" }).click();
  await expect(page.getByText("Nothing is marked as critical")).toBeVisible();
  await look(page);
  await open(page, "code/wallet/add");
  await page.getByRole("textbox", { name: "Path" }).fill(".forge/critical");
  await page.getByRole("textbox", { name: "Text of critical" }).click();
  await page.keyboard.type("src/pay.rs#pay -- moves money\nsrc/pay.rs:6 -- too short, and the bank blocks us\nsrc/old.rs -- was here once");
  await look(page);
  await page.getByRole("button", { name: "Save as a commit" }).click();
  await expect(page.locator("#L1")).toContainText("moves money");

  await say(page, "Whoever opens the file sees who owns it, and which parts to be careful with.");
  await open(page, "code/wallet/files/src/pay.rs");
  await expect(page.getByText("Owned by")).toBeVisible();
  await expect(page.getByText("moves money")).toBeVisible();
  await expect(page.locator("#L13[data-marked]")).toBeVisible();
  await look(page);
  await shot(page, "critical");
  await page.getByRole("link", { name: "pay", exact: true }).click();
  await expect(page).toHaveURL(/#L13-L22$/);
  await look(page);

  await say(page, "A mark that no longer covers anything is pointed out, so that nothing loses its protection unnoticed.");
  await page.getByRole("link", { name: "Rules" }).click();
  await expect(page.getByText("Nothing here is covered by src/old.rs.")).toBeVisible();
  await expect(page.getByText("Every file has an owner.")).toBeVisible();
  await look(page);
  await shot(page, "owners");

  await say(page, "Now a rule: changes to critical code need two approvals. Everything else goes on as before.");
  await page.getByRole("button", { name: "Add a rule" }).click();
  await page.getByRole("combobox", { name: "Who can push directly" }).selectOption({ label: "Everyone who can write" });
  await page.getByRole("spinbutton", { name: "Approvals for critical code" }).fill("2");
  await look(page);
  await page.getByLabel("Why", { exact: true }).fill("So that main always works");
  await page.getByRole("button", { name: "Save rule" }).click();
  await expect(page.getByText("2 approvals are needed for changes to critical code.")).toBeVisible();
  await look(page);
  wallet.git("pull", "-q", "origin", "main");
  wallet.commit("Say what it is for", { "README.md": "# Wallet\n\nPays.\n" });
  wallet.git("push", "-q", "origin", "main");
  wallet.commit("Try only once", { "src/pay.rs": pay(1) });
  expect(() => wallet.git("push", "-q", "origin", "main")).toThrow(/main needs 2 approving reviews/);

  await say(page, "The same holds for an edit made here.");
  await open(page, "code/wallet/edit/src/pay.rs");
  const text = page.getByRole("textbox", { name: "Text of pay.rs" });
  await text.click();
  await page.keyboard.press("ControlOrMeta+End");
  await page.keyboard.press("ArrowUp");
  await page.keyboard.press("ArrowUp");
  await page.keyboard.press("End");
  await page.keyboard.type(" // for now");
  await look(page);
  await page.getByRole("textbox", { name: "Branch" }).fill("main");
  await page.getByRole("button", { name: "Save as a commit" }).click();
  await expect(page.getByText("main needs 2 approving reviews.")).toBeVisible();
  await look(page);
});

test("a credential is kept out, and allowed only with a reason", { tag: "@film" }, async ({ page }) => {
  await signIn(page);
  await open(page, "code");
  await page.getByRole("button", { name: "New repository" }).click();
  await page.getByRole("textbox", { name: "Name" }).fill("deploy");
  await page.getByRole("button", { name: "Create repository" }).click();
  await expect(page.getByText("Nothing has been pushed yet")).toBeVisible();
  const deploy = new Project("deploy");
  deploy.commit("Start", { "README.md": "# Deploy\n" });
  deploy.git("push", "-q", "origin", "main");

  await say(page, "Someone is about to save a file with an access key in it.");
  await page.getByRole("link", { name: "README.md", exact: true }).click();
  await page.getByRole("link", { name: "Edit", exact: true }).click();
  await page.getByRole("textbox", { name: "Text of README.md" }).click();
  await page.keyboard.press("ControlOrMeta+End");
  // In two parts, so that this file has none.
  await page.keyboard.type("\nKEY=" + ["AKIA", "Q7WXN2PLR5TVZK3M"].join(""));
  await look(page);
  await page.getByRole("button", { name: "Save as a commit" }).click();
  await say(page, "It is refused before anything is saved, and says what to do.");
  const refusal = page.getByText("This contains what looks like a credential");
  await expect(refusal).toContainText("an AWS access key in README.md, line 3");
  await look(page);
  const code = /\(([0-9a-f]{16})\)/.exec((await refusal.textContent()) ?? "")?.[1] ?? "";
  // The same with git, also when a later commit takes it out again.
  deploy.commit("Set the key", { env: ["KEY=AKIA", "Q7WXN2PLR5TVZK3M\n"].join("") });
  deploy.commit("Take it out", { env: "KEY=\n" });
  expect(() => deploy.git("push", "-q", "origin", "main")).toThrow(new RegExp(`an AWS access key in env, line 1 \\(${code}\\)`));

  await say(page, "This key was replaced already, so it opens nothing. Someone who manages the repository can allow it.");
  await open(page, "code/deploy/security");
  await expect(page.getByText("None were found")).toBeVisible();
  await page.getByRole("button", { name: "Allow what was refused" }).click();
  await page.getByRole("textbox", { name: "Code", exact: true }).fill(code);
  await page.getByRole("textbox", { name: "Why it does no harm" }).fill("Replaced on Monday. It opens nothing any more.");
  await look(page);
  await page.getByRole("button", { name: "Allow credential" }).click();
  await expect(page.getByText("Allowed before it was pushed")).toBeVisible();

  await say(page, "Then the push goes through, and the reason stays on record.");
  deploy.git("push", "-q", "origin", "main");
  await expect(page.getByRole("link", { name: "An AWS access key" })).toBeVisible();
  await expect(page.getByText("Allowed by")).toContainText("Sam");
  await look(page);
  await shot(page, "credentials");
});

test("a version is released with notes from what changed and a file to download", { tag: "@film" }, async ({ page }) => {
  await signIn(page);
  await open(page, "code");
  await page.getByRole("button", { name: "New repository" }).click();
  await page.getByRole("textbox", { name: "Name" }).fill("meter");
  await page.getByRole("button", { name: "Create repository" }).click();
  await expect(page.getByText("Nothing has been pushed yet")).toBeVisible();
  const meter = new Project("meter");
  meter.commit("Count steps", { "README.md": "# Meter\n" });
  meter.git("push", "-q", "origin", "main");
  meter.git("tag", "v1.0");
  meter.git("push", "-q", "origin", "v1.0");

  const release = async (tag: string) => {
    await page.getByRole("button", { name: "New release" }).click();
    await page.getByRole("textbox", { name: "Tag" }).fill(tag);
    await page.getByRole("button", { name: "Add what changed" }).click();
    await expect(page.getByText("Edit it as you like.")).toBeVisible();
  };
  await say(page, "The first version gets a release. Its notes begin with what is in it.");
  await page.getByRole("link", { name: "Releases" }).click();
  await expect(page.getByText("No releases yet")).toBeVisible();
  await release("v1.0");
  await look(page);
  await page.getByRole("button", { name: "Save release" }).click();
  await expect(page.getByRole("heading", { name: "v1.0 Latest" })).toBeVisible();
  await look(page);

  await say(page, "Work goes on. The next release starts as a draft, with only what changed since the last one.");
  meter.commit("Show distance in kilometres", { "src/distance.py": "def km(m):\n    return m / 1000\n" });
  meter.commit("Fix counting on stairs", { "src/stairs.py": "UP = 2\n" });
  meter.git("push", "-q", "origin", "main");
  await release("v1.1");
  await expect(page.getByText("Added what changed since v1.0.")).toBeVisible();
  await page.getByRole("textbox", { name: "Title" }).fill("Stairs and distance");
  await page.getByRole("dialog").locator('input[type="file"]').setInputFiles([{ name: "meter-1.1.txt", mimeType: "text/plain", buffer: Buffer.from("The meter\n") }]);
  await expect(page.getByText("meter-1.1.txt")).toBeVisible();
  await page.getByRole("checkbox", { name: "Save as a draft" }).check();
  await look(page);
  await page.getByRole("button", { name: "Save release" }).click();
  await expect(page.getByRole("heading", { name: "Stairs and distance Draft" })).toBeVisible();
  await look(page);
  expect(meter.git("ls-remote", "--tags", "origin")).not.toContain("v1.1");

  await say(page, "Publishing makes a signed tag, and everyone who can read the repository sees the release.");
  await page.getByRole("button", { name: "Publish" }).click();
  await expect(page.getByRole("heading", { name: "Stairs and distance Latest" })).toBeVisible();
  await expect(page.getByText("Fix counting on stairs")).toBeVisible();
  await look(page);
  await shot(page, "releases");
  meter.git("fetch", "-q", "--tags");
  expect(meter.git("cat-file", "-t", "v1.1")).toBe("tag");
  const href = await page.getByRole("link", { name: "meter-1.1.txt" }).getAttribute("href");
  expect(await (await page.request.get(href ?? "")).text()).toBe("The meter\n");
});

test("code is found in every repository, and a name leads to where it is defined and used", { tag: "@film" }, async ({ page }) => {
  await signIn(page);
  const create = async (name: string) => {
    await open(page, "code");
    await page.getByRole("button", { name: "New repository" }).click();
    await page.getByRole("textbox", { name: "Name" }).fill(name);
    await page.getByRole("button", { name: "Create repository" }).click();
    await expect(page.getByText("Nothing has been pushed yet")).toBeVisible();
    return new Project(name);
  };
  await say(page, "Two repositories: a shop, and the wallet it pays with.");
  const wallet = await create("savings");
  wallet.commit("Keep money", { "wallet.py": 'class Wallet:\n    """Money someone has with us."""\n\n    def __init__(self):\n        self.cents = 0\n\n    def withdraw(self, cents):\n        if cents > self.cents:\n            raise ValueError("not enough money")\n        self.cents -= cents\n' });
  wallet.git("push", "-q", "origin", "main");
  const shop = await create("webshop");
  shop.commit("Sell things", {
    "shop/orders.py": "from wallet import Wallet\n\n\ndef total(items):\n    return sum(i.cents for i in items)\n\n\ndef place(wallet, items):\n    # withdraw first, so that nothing is sent unpaid\n    wallet.withdraw(total(items))\n    return send(items)\n",
    "shop/refunds.py": "from shop.orders import total\n\n\ndef refund(wallet, items):\n    wallet.cents += total(items)\n",
    "README.md": "# Shop\n\nTo withdraw money, see savings.\n",
  });
  shop.git("push", "-q", "origin", "main");

  await say(page, "One search looks through every repository you can read.");
  await open(page, "code");
  await page.getByRole("searchbox", { name: "Search code" }).fill("withdraw");
  await page.getByRole("button", { name: "Search", exact: true }).click();
  const found = page.getByRole("list", { name: "What was found" });
  // The index is a moment behind what is pushed.
  await expect(async () => {
    if ((await found.getByRole("link", { name: /webshop|savings/ }).count()) >= 3) return;
    await page.reload();
    await expect(found.getByRole("link", { name: "webshop/shop/orders.py" })).toBeVisible({ timeout: 1000 });
    await expect(found.getByRole("link", { name: "savings/wallet.py" })).toBeVisible({ timeout: 1000 });
  }).toPass();
  await expect(found.getByRole("link", { name: "webshop/README.md" })).toBeVisible();
  await look(page);
  await shot(page, "search");
  await say(page, "Narrow it down by language or folder, or search with a regular expression.");
  await page.getByRole("searchbox").fill("/def \\w+\\(wallet/ lang:python");
  await page.getByRole("button", { name: "Search", exact: true }).click();
  await expect(found.getByRole("link", { name: "webshop/shop/refunds.py" })).toBeVisible();
  await expect(found.getByRole("link", { name: "webshop/README.md" })).toHaveCount(0);
  await look(page);

  await say(page, "A result opens the file at that line.");
  await found.getByRole("link", { name: /def place/ }).click();
  await expect(page.getByText("Line 8 is marked")).toBeVisible();
  await look(page);
  await say(page, "Click a name to see where it is defined, here in the other repository, and where it is used. A comment is not a use.");
  await page.locator("#L10 span", { hasText: "withdraw" }).last().click();
  const names = page.getByRole("complementary", { name: "Where a name is defined and used" });
  await expect(names.getByRole("link", { name: "Method Wallet.withdraw savings/wallet.py:7" })).toBeVisible();
  await expect(names.getByRole("link", { name: "shop/orders.py", exact: true })).toBeVisible();
  await expect(names.getByRole("link", { name: /withdraw first/ })).toHaveCount(0);
  await look(page);
  await say(page, "The same from the keyboard: N, then the name.");
  await names.getByRole("textbox", { name: "Name to look up" }).fill("total");
  await names.getByRole("textbox", { name: "Name to look up" }).press("Enter");
  await expect(names.getByRole("link", { name: "Function total shop/orders.py:4" })).toBeVisible();
  await expect(names.getByRole("link", { name: "shop/refunds.py", exact: true })).toBeVisible();
  await look(page);
  await shot(page, "names");
  await names.getByRole("link", { name: "Function total shop/orders.py:4" }).click();
  await expect(page.getByText("Line 4 is marked")).toBeVisible();
  await look(page);
});

test("a repository is copied, kept up to date, renamed, closed, archived, deleted and restored", { tag: "@film" }, async ({ page }) => {
  await signIn(page);
  await say(page, "A small library that others build on.");
  await open(page, "code");
  await page.getByRole("button", { name: "New repository" }).click();
  await page.getByRole("textbox", { name: "Name" }).fill("compass");
  await page.getByRole("button", { name: "Create repository" }).click();
  await expect(page.getByText("Nothing has been pushed yet")).toBeVisible();
  const compass = new Project("compass");
  compass.commit("Point north", { "README.md": "# Compass\n\nPoints north.\n", "north.py": "def north():\n    return 0\n" });
  compass.git("push", "-q", "origin", "main");
  await expect(page.getByRole("link", { name: "north.py" })).toBeVisible();

  await say(page, "Anyone who can read it can have a copy of their own.");
  await page.getByRole("button", { name: "Fork" }).click();
  await page.getByRole("textbox", { name: "Name of your copy" }).fill("compass-south");
  await look(page);
  await page.getByRole("button", { name: "Fork repository" }).click();
  await expect(page.getByText("A copy of compass")).toBeVisible();
  await expect(page.getByText("This branch is the same in both")).toBeVisible();
  await look(page);
  await say(page, "The original moves on. The copy says how far it is behind, and catches up with one press.");
  compass.commit("Point north more exactly", { "north.py": "def north():\n    return 0.0\n" });
  compass.git("push", "-q", "origin", "main");
  await page.reload();
  await expect(page.getByText("1 commit behind")).toBeVisible();
  await look(page);
  await page.getByRole("button", { name: "Sync fork" }).click();
  await expect(page.getByText("This branch is the same in both")).toBeVisible();
  await look(page);

  await say(page, "Before more people can read it, you are told what that means.");
  await page.getByRole("link", { name: "compass", exact: true }).click();
  await page.getByRole("link", { name: "Settings" }).click();
  await expect(page.getByRole("link", { name: "compass-south" })).toBeVisible();
  await page.getByRole("button", { name: "Change visibility" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("combobox", { name: "Who can read it" }).selectOption("public");
  await expect(dialog.getByText("Anyone can read all of it")).toBeVisible();
  await look(page);
  await shot(page, "visibility");
  await dialog.getByRole("textbox", { name: "Name of the repository" }).fill("compass");
  await dialog.getByRole("button", { name: "Change visibility" }).click();
  await expect(page.getByText("Public", { exact: true })).toBeVisible();

  await say(page, "A new name. The old address still leads here.");
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await dialog.getByRole("textbox", { name: "Name" }).fill("pathfinder");
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("heading", { name: "pathfinder" })).toBeVisible();
  await open(page, "code/compass");
  await expect(page.getByRole("heading", { name: "pathfinder" })).toBeVisible();
  await look(page);
  compass.git("fetch", "-q");

  await say(page, "Archived, it can be read and not changed.");
  await page.getByRole("link", { name: "Settings" }).click();
  await page.getByRole("button", { name: "Archive" }).click();
  await expect(page.getByText("This repository is archived.")).toBeVisible();
  await look(page);
  await page.getByRole("button", { name: "Open again" }).click();
  await expect(page.getByText("This repository is archived.")).toHaveCount(0);

  await say(page, "Deleted, it is gone for everyone, and can come back for 30 days.");
  await page.getByRole("button", { name: "Delete" }).click();
  await dialog.getByRole("textbox", { name: "Name of the repository" }).fill("pathfinder");
  await look(page);
  await dialog.getByRole("button", { name: "Delete repository" }).click();
  await expect(page.getByRole("heading", { name: "Deleted repositories" })).toBeVisible();
  const line = page.getByRole("listitem").filter({ hasText: "pathfinder" });
  await look(page);
  await shot(page, "deleted");
  await line.getByRole("button", { name: "Restore" }).click();
  await expect(page.getByRole("heading", { name: "pathfinder" })).toBeVisible();
  await expect(page.getByRole("link", { name: "north.py" })).toBeVisible();
  await look(page);
});

test("someone who can only read changes a copy on screen, and the change comes back", { tag: "@film" }, async ({ page, browser, request }) => {
  const lea = await member(browser, "Lea Brandt");
  await Agent.owner(request).use("code_create", { name: "lantern", description: "Lights for the garden", visibility: "organization" });
  const lantern = new Project("lantern");
  lantern.commit("Light the garden", { "light.py": "def light():\n    return 'cold white'\n" });
  lantern.git("push", "-q", "origin", "main");
  await page.context().addCookies(lea.cookies);
  await open(page, "code/lantern/files/light.py");
  await say(page, "Lea can read this repository, and not change it. She wants warmer light.");
  await page.getByRole("link", { name: "Edit", exact: true }).click();
  await expect(page.getByText("You can read this repository, not change it")).toBeVisible();
  await look(page);
  await say(page, "So she makes a copy of her own, and goes on with the same file.");
  await page.getByRole("button", { name: "Fork" }).click();
  await page.getByRole("textbox", { name: "Name of your copy" }).fill("lantern-lea");
  await page.getByRole("button", { name: "Fork repository" }).click();
  const text = page.getByRole("textbox", { name: "Text of light.py" });
  await text.click();
  await page.keyboard.press("ControlOrMeta+a");
  await page.keyboard.type("def light():\n    return 'warm white'");
  await page.getByRole("textbox", { name: "What this changes" }).fill("Make the light warm");
  await page.getByRole("textbox", { name: "Why" }).fill("Cold light keeps the hedgehogs awake.");
  await look(page);
  await page.getByRole("button", { name: "Save as a commit" }).click();
  await expect(page.getByText("Saved to main")).toBeVisible();
  await open(page, "code/lantern-lea");
  await expect(page.getByText("1 commit of its own")).toBeVisible();
  await say(page, "Her copy has something the original lacks. One press proposes it there.");
  await page.getByRole("link", { name: "Propose to lantern" }).click();
  await expect(page.getByText("From lantern-lea")).toBeVisible();
  await page.getByRole("textbox", { name: "Title" }).fill("Make the light warm");
  await page.getByRole("textbox", { name: "What was asked, and what this changes" }).fill("Cold light keeps the hedgehogs awake.");
  await look(page);
  await page.getByRole("button", { name: "Open pull request" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Make the light warm" })).toBeVisible();
  const pull = new URL(page.url()).pathname.split("/").slice(2).join("/");
  await look(page);
  await shot(page, "from-a-copy");

  await page.context().clearCookies();
  await signIn(page, pull);
  await say(page, "Sam looks after the original. The commits come from someone who cannot write here, so Sam reads them first.");
  await look(page);
  await page.getByRole("button", { name: "Accept commits from outside" }).first().click();
  const sure = page.getByRole("alertdialog");
  await sure.getByRole("button", { name: "Accept commits from outside" }).click();
  await look(page);
  await page.getByRole("button", { name: "Merge", exact: true }).click();
  await sure.getByRole("button", { name: "Merge", exact: true }).click();
  await expect(page.getByText("Merged").first()).toBeVisible();
  await look(page);
  await open(page, "code/lantern/files/light.py");
  await expect(page.locator(".file")).toContainText("warm white");
  await say(page, "Her change is in the original. Any line leads to the pull request that explains it.");
  await look(page);
  await page.locator("#L2 .code-number").click();
  const why = page.getByRole("region", { name: "Why these lines are here" });
  await look(page);
  await why.getByRole("link", { name: /^Pull request/ }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Make the light warm" })).toBeVisible();
  await expect(page.getByText("Cold light keeps the hedgehogs awake.")).toBeVisible();
  await look(page);
});

test("a repository is kept in step with another Git host, which then decides its branches", { tag: "@film" }, async ({ page }) => {
  await signIn(page);
  const create = async (name: string) => {
    await open(page, "code");
    await page.getByRole("button", { name: "New repository" }).click();
    await page.getByRole("textbox", { name: "Name" }).fill(name);
    await page.getByRole("button", { name: "Create repository" }).click();
    await expect(page.getByText("Nothing has been pushed yet")).toBeVisible();
  };
  await say(page, "A project that lives on another Git host. Here a second repository stands in for it.");
  await create("sundial-elsewhere");
  const there = new Project("sundial-elsewhere");
  there.commit("Tell the time", { "README.md": "# Sundial\n\nTells the time by day.\n" });
  there.git("push", "-q", "origin", "main");
  await create("sundial");
  await say(page, "Its address and an access token are all it takes. The token is kept sealed.");
  await page.getByRole("link", { name: "Settings" }).click();
  await page.getByRole("button", { name: "Add a mirror" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("combobox", { name: "Which side decides" }).selectOption("from");
  const { host } = new URL(process.env.E2E_URL ?? "");
  await dialog.getByRole("textbox", { name: "Address" }).fill(`http://${host}/git/${org}/sundial-elsewhere`);
  await dialog.getByLabel("Password or access token").fill("not the right one");
  await look(page);
  await dialog.getByRole("button", { name: "Set mirror" }).click();
  await say(page, "If something is wrong, it says what, and what to do.");
  await expect(page.getByText("Not in step")).toBeVisible();
  await expect(page.getByText("It refused the name and password.")).toBeVisible();
  await look(page);
  await shot(page, "mirror-failing");
  const mirrors = page.getByRole("list", { name: "Mirrors" });
  await mirrors.getByRole("button", { name: "Edit" }).click();
  await dialog.getByLabel("Password or access token").fill(process.env.E2E_TOKEN ?? "");
  await dialog.getByRole("button", { name: "Set mirror" }).click();
  await expect(page.getByText("In step", { exact: true })).toBeVisible();
  await look(page);
  await shot(page, "mirror");

  await say(page, "The code is here. Its branch is marked: the other host decides it, so it can be neither changed nor protected here.");
  await page.getByRole("link", { name: "Files" }).click();
  await expect(page.getByText("Tells the time by day.")).toBeVisible();
  await page.getByRole("link", { name: "Branches" }).click();
  await expect(page.getByText(`Decided by ${host}`)).toBeVisible();
  await look(page);
  const here = new Project("sundial");
  here.git("fetch", "-q", "origin");
  here.git("reset", "-q", "--hard", "origin/main");
  here.commit("Tell it at night", { "night.md": "A lamp.\n" });
  expect(() => here.git("push", "-q", "origin", "main")).toThrow(/is decided by/);

  await say(page, "What changes there comes here every five minutes, or at once if you ask.");
  there.commit("Tell it more exactly", { "README.md": "# Sundial\n\nTells the time to the minute.\n" });
  there.git("push", "-q", "origin", "main");
  await page.getByRole("link", { name: "Settings" }).click();
  await mirrors.getByRole("button", { name: "Mirror now" }).click();
  await page.getByRole("link", { name: "Files" }).click();
  await expect(page.getByText("Tells the time to the minute.")).toBeVisible();
  await look(page);
});

/** What npm writes for these packages, each with its version, license, and whether it was asked for. */
const lockFile = (all: [string, string, string, boolean][]): string => {
  const asked = Object.fromEntries(all.filter((x) => x[3]).map(([name, version]) => [name, `^${version}`]));
  const packages = all.map(([name, version, license]) => [`node_modules/${name}`, { version, resolved: `https://registry.npmjs.org/${name}/-/${name}-${version}.tgz`, license }]);
  return JSON.stringify({ name: "orchard", lockfileVersion: 3, packages: { "": { name: "orchard", dependencies: asked }, ...Object.fromEntries(packages) } }, null, 2);
};

test("a repository shows what it is made of, and which of it is known to be vulnerable", { tag: "@film" }, async ({ page }) => {
  await signIn(page);
  await say(page, "A small web shop. Its lock file names every package it uses.");
  await open(page, "code");
  await page.getByRole("button", { name: "New repository" }).click();
  await page.getByRole("textbox", { name: "Name" }).fill("orchard");
  await page.getByRole("button", { name: "Create repository" }).click();
  await expect(page.getByText("Nothing has been pushed yet")).toBeVisible();
  const shop = new Project("orchard");
  const packages = (lodash: string): [string, string, string, boolean][] => [
    ["express", "4.21.2", "MIT", true],
    ["lodash", lodash, "MIT", true],
    ["qs", "6.13.0", "BSD-3-Clause", false],
    ["semver", "7.5.1", "ISC", false],
  ];
  shop.commit("Open the shop", { "README.md": "# Orchard\n\nSells apples.\n", "package-lock.json": lockFile(packages("4.17.20")) });
  shop.git("push", "-q", "origin", "main");
  await page.getByRole("link", { name: "Dependencies" }).click();
  const list = page.getByRole("list", { name: "Packages", exact: true });
  await expect(list.getByRole("listitem")).toHaveCount(4);
  await say(page, "Each package with its version and license. They can be narrowed down, here to one license.");
  await look(page);
  await shot(page, "dependencies");
  await page.getByRole("combobox", { name: "License" }).selectOption("BSD-3-Clause");
  await expect(list.getByRole("listitem")).toHaveCount(1);
  await look(page);
  await page.getByRole("combobox", { name: "License" }).selectOption("");
  await page.getByRole("checkbox", { name: "Only those asked for here" }).check();
  await expect(list.getByRole("listitem")).toHaveCount(2);
  await look(page);

  await say(page, "Published vulnerabilities are compared with these versions, without telling anyone which packages are used.");
  await page.getByRole("link", { name: "Security", exact: true }).first().click();
  const known = page.getByRole("list", { name: "Known vulnerabilities" });
  await expect(known.getByRole("listitem")).toHaveCount(3);
  await expect(known.getByText("Command Injection in lodash")).toBeVisible();
  await look(page);
  await shot(page, "vulnerabilities");
  await say(page, "One does no harm here. It is dismissed, with a reason that stays on record.");
  const semver = known.getByRole("listitem").filter({ hasText: "semver" });
  await semver.getByRole("button", { name: "Dismiss" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("textbox", { name: "Why it does no harm here" }).fill("It only reads versions that we write ourselves.");
  await look(page);
  await dialog.getByRole("button", { name: "Dismiss vulnerability" }).click();
  await expect(semver.getByText(/^Dismissed by/)).toBeVisible();
  await look(page);

  await say(page, "The other two are fixed in 4.17.21. Once that is on the main branch, they are gone.");
  shop.commit("Update lodash", { "package-lock.json": lockFile(packages("4.17.21")) });
  shop.git("push", "-q", "origin", "main");
  await expect(known.getByText(/^Gone/)).toHaveCount(2);
  await look(page);
  await shot(page, "vulnerabilities-gone");
});

test("a repository goes to another organization, and its old address leads there", { tag: "@film" }, async ({ page }) => {
  await Keys.on(page);
  await page.goto("/");
  await say(page, "Mia looks after two organizations: a studio, and the foundation it sets up.");
  await signUp(page, "Mia Lund", "mia@example.com");
  for (const name of ["Tide Studio", "Tide Foundation"]) {
    if (name === "Tide Foundation") {
      await page.goto("/account");
      await page.getByRole("button", { name: "New organization" }).click();
    }
    await page.getByRole("textbox", { name: "Name", exact: true }).fill(name);
    await page.getByRole("button", { name: "Create organization" }).click();
    await expect(page.getByRole("navigation", { name: "Main screens" }).first()).toBeVisible();
  }
  const edit = async (op: string, data: object) => expect((await page.request.post(`/api/v1/tide-studio/${op}`, { data })).ok()).toBe(true);
  await edit("code.create", { name: "tides", description: "When the water is high" });
  await edit("code.edit", { repo: "tides", message: "Tell the tides", changes: [{ do: "add", path: "README.md", text: "# Tides\n\nHigh water twice a day.\n" }, { do: "add", path: "src/tides.py", text: "def high():\n    return (6, 18)\n" }] });

  await say(page, "The studio's library is to belong to the foundation. In its settings, Mia makes a code for that.");
  await page.goto("/tide-studio/code/tides/settings");
  await look(page);
  await page.getByRole("button", { name: "Transfer", exact: true }).click();
  await expect(page.getByText("Pull requests and tickets stay here.")).toBeVisible();
  await page.getByRole("textbox", { name: "Name of the repository" }).fill("tides");
  await look(page);
  await shot(page, "transfer");
  await page.getByRole("button", { name: "Make the code" }).click();
  const code = (await page.locator(".copyable code").textContent()) ?? "";
  expect(code).toMatch(/^tide-studio\.[0-9a-f]{64}$/);
  await look(page);
  await page.keyboard.press("Escape");
  await expect(page.getByText("Waiting for someone to use the code")).toBeVisible();

  await say(page, "Someone in the foundation uses the code. Here that is Mia again.");
  await page.goto("/tide-foundation/code");
  await page.getByRole("button", { name: "Take over" }).click();
  await page.getByRole("textbox", { name: "Code" }).fill(code);
  await page.getByRole("textbox", { name: "Name" }).fill("tide-tables");
  await look(page);
  await page.getByRole("button", { name: "Take over repository" }).click();
  await say(page, "The repository arrives by itself, closed to everyone else until she invites them.");
  await expect(page.getByRole("link", { name: "tide-tables" })).toBeVisible();
  await expect(page.getByText("Private")).toBeVisible();
  await look(page);
  await shot(page, "transfer-arrived");

  await say(page, "A link to the old place still works. It leads to the same file at the new one.");
  await page.goto("/tide-studio/code/tides/files/src/tides.py");
  await expect(page).toHaveURL(/\/tide-foundation\/code\/tide-tables\/files\/src\/tides\.py$/);
  await expect(page.getByText("return (6, 18)")).toBeVisible();
  await look(page);
  await say(page, "The studio does not list it any more.");
  await page.goto("/tide-studio/code");
  await expect(page.getByText("No repositories yet")).toBeVisible();
  await look(page);

  await say(page, "The code worked once. Nobody can use it again.");
  await page.getByRole("button", { name: "Take over" }).click();
  await page.getByRole("textbox", { name: "Code" }).fill(code);
  await page.getByRole("textbox", { name: "Name" }).fill("again");
  await page.getByRole("button", { name: "Take over repository" }).click();
  await expect(page.getByText("Could not be taken over")).toBeVisible();
  await look(page);
});

test("a map says what each part does, and which part changes while no person looks", { tag: "@film" }, async ({ page, request }) => {
  // It keeps a file open for as long as a person would to read it.
  test.slow();
  const boss = Agent.owner(request);
  const { id } = await boss.use("code_create", { name: "patisserie" });
  const agent = await Agent.at(request, "Miller", `repo:${id}`);
  const shop = new Project("patisserie", "Miller", agent.token);
  const rust = (name: string, uses: string[]) => `[package]\nname = "${name}"\n\n[dependencies]\n${uses.map((u) => `${u}.workspace = true\n`).join("")}`;
  const daysAgo = (n: number) => new Date(Date.now() - n * 86_400_000);
  shop.when = daysAgo(20);
  shop.commit("Open the patisserie", {
    "Cargo.toml": "[workspace]\nmembers = [\"ovens\", \"orders\", \"tills\"]\n",
    "README.md": "# Patisserie\n\nBakes what was ordered, and nothing else.\n",
    "orders/Cargo.toml": rust("orders", []),
    "orders/src/lib.rs": "//! Takes orders and remembers who wants what, and when.\n\npub struct Order {\n    pub loaves: u32,\n}\n",
    "ovens/Cargo.toml": rust("ovens", ["orders"]),
    "ovens/src/lib.rs": "use orders::Order;\n\npub fn heat(o: &Order) -> u32 {\n    180 + o.loaves\n}\n",
    "tills/Cargo.toml": rust("tills", ["orders"]),
    "tills/src/lib.rs": "//! Works out what an order costs, and takes the money.\n\nuse orders::Order;\n\npub fn price(o: &Order) -> u32 {\n    o.loaves * 4\n}\n",
  });
  for (let n = 1; n <= 6; n++) {
    shop.when = daysAgo(18 - n);
    shop.commit(`Bake hotter, step ${n}`, { "ovens/src/lib.rs": `use orders::Order;\n\npub fn heat(o: &Order) -> u32 {\n    ${180 + 10 * n} + o.loaves\n}\n` });
  }
  shop.git("push", "-q", "origin", "main");
  const read = async () => (await boss.use("code_map", { repo: "patisserie" })).commit !== null;
  await expect.poll(read).toBe(true);
  await agent.use("code_describe_part", { repo: "patisserie", part: "ovens", text: "Decides how hot the ovens get for an order. The more loaves, the hotter." });

  await signIn(page);
  await say(page, "An agent has built most of this patisserie's software. The map says what it consists of.");
  await open(page, "code/patisserie");
  await page.getByRole("link", { name: "Map", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Look at these first" })).toBeVisible();
  const first = page.getByRole("table", { name: "Look at these first" });
  await expect(first.getByRole("link", { name: "ovens" })).toBeVisible();
  await expect(first.getByText("7 changes that no person has looked at")).toBeVisible();
  await expect(first.getByText("Written by a program")).toBeVisible();
  const others = page.getByRole("table", { name: "Parts" });
  await expect(others.getByText("Works out what an order costs, and takes the money.")).toBeVisible();
  await expect(others.getByText("Bakes what was ordered, and nothing else.")).toBeVisible();
  await say(page, "The ovens changed seven times, and no person has looked. So they come first.");
  await look(page);
  await shot(page, "map");

  await first.getByRole("link", { name: "ovens" }).click();
  await expect(page.getByRole("heading", { name: "ovens" })).toBeVisible();
  await say(page, "The agent described it, and the page says so. It also shows what this part uses, and where.");
  await expect(page.getByRole("list", { name: "It depends on" }).getByRole("link", { name: "orders" })).toBeVisible();
  await expect(page.getByRole("list", { name: "What changed lately" }).getByRole("listitem")).toHaveCount(7);
  await look(page);
  await shot(page, "map-part");
  await say(page, "Someone who knows better corrects it. No program can change that again.");
  await page.getByRole("button", { name: "Correct this" }).click();
  await page.getByRole("textbox", { name: "What it does" }).fill("Decides how hot the ovens get: 240 degrees, and one more for each loaf.");
  await look(page);
  await page.getByRole("button", { name: "Save description" }).click();
  // The same words are in the field until it closes.
  await expect(page.getByRole("paragraph").filter({ hasText: "one more for each loaf" })).toBeVisible();
  await expect(page.getByText("Written by a program")).toBeHidden();
  await expect(agent.use("code_describe_part", { repo: "patisserie", part: "ovens", text: "Something else." })).rejects.toThrow("A person wrote this");
  await look(page);

  await say(page, "Then they read the code itself, starting from the place that the map names.");
  await page.getByRole("list", { name: "It depends on" }).getByRole("link", { name: "such as lib.rs" }).click();
  await expect(page.getByText("240 + o.loaves")).toBeVisible();
  // A file counts as read once it was open for ten seconds.
  const seen = async () => (await boss.use("code_part", { repo: "patisserie", part: "ovens" })).looks.length;
  await expect.poll(seen, { timeout: 30_000 }).toBe(1);
  await say(page, "Now the map knows that a person has looked, and the ovens no longer stand out.");
  await page.getByRole("link", { name: "Map", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Look at these first" })).toBeHidden();
  await expect(page.getByRole("row", { name: /ovens/ }).getByText(/^Read/)).toBeVisible();
  await look(page);

  await say(page, "When the code changes, the page says that the description may no longer be right.");
  shop.when = undefined;
  shop.commit("Bake at one heat", { "ovens/src/lib.rs": "pub fn heat() -> u32 {\n    200\n}\n" });
  shop.git("push", "-q", "origin", "main");
  await expect(page.getByText("Out of date: the code changed since")).toBeVisible();
  await look(page);
  await shot(page, "map-old");
});

test("the list of repositories says what fails, what waits and what changed last in each", async ({ page, request }) => {
  const boss = Agent.owner(request);
  const { id } = await boss.use("code_create", { name: "winery", description: "Counts the bottles in the cellar" });
  await boss.use("code_create", { name: "pearyard", description: "Knows when the pears are ripe" });
  await boss.use("code_create", { name: "meadow" });
  const project = new Project("winery");
  const commit = project.commit("Count what is on the shelves", { "count.txt": "12\n" });
  project.git("push", "-q", "origin", "main");
  new Project("pearyard").commit("Look at the pears every day", { "pears.txt": "green\n" });
  project.git("checkout", "-q", "-b", "cellar");
  project.commit("Count the cellar too", { "count.txt": "40\n" });
  project.git("push", "-q", "origin", "cellar");
  await boss.use("pulls_create", { repo: "winery", branch: "cellar", title: "Count the cellar too", description: "Most bottles are down there." });
  await boss.use("checks_report", { repo: id, commit, name: "stocktaking", state: "failed" });

  await signIn(page);
  await goTo(page, "Code");
  const row = (name: string) => page.getByRole("list", { name: "Repositories" }).getByRole("listitem").filter({ has: page.getByRole("link", { name, exact: true }) });
  await expect(row("winery")).toContainText("stocktaking (reported) fails");
  await expect(row("winery")).toContainText("Count what is on the shelves");
  await expect(row("meadow")).toContainText("Nothing pushed yet");
  await shot(page, "repositories");
  await page.setViewportSize({ width: 390, height: 844 });
  await shot(page, "repositories-phone");
  await page.setViewportSize({ width: 1280, height: 800 });
  await row("winery").getByRole("link", { name: "1 pull request" }).click();
  await expect(page.getByRole("link", { name: "Count the cellar too" })).toBeVisible();
  await open(page, "code/winery/rules");
  await expect(page.getByText("No owners yet.")).toBeVisible();
  await shot(page, "rules-empty");
});

test("someone reports a vulnerability, and only those who can fix it read it", { tag: "@film" }, async ({ page, browser, request }) => {
  test.slow();
  await Agent.owner(request).use("code_create", { name: "foghorn", description: "Warns ships when nobody can see the coast", visibility: "organization" });
  const nora = await member(browser, "Nora Quist");
  const otto = await member(browser, "Otto Brill");
  const become = async (cookies: typeof nora.cookies) => {
    await page.context().clearCookies();
    await page.context().addCookies(cookies);
  };
  const wrong = "Anyone can switch the horn off";

  await become(nora.cookies);
  await open(page, "code/foghorn/security");
  await say(page, "Nora found a way to do harm. A ticket would tell everyone, so she reports it in private.");
  await page.getByRole("button", { name: "Report a vulnerability" }).click();
  await page.getByRole("textbox", { name: "What is wrong" }).fill(wrong);
  await page.getByRole("textbox", { name: "How to see it" }).fill("Send `off` to port 7000. Nothing asks who you are.\n\nA ship in the fog would not know that the coast is near.");
  await page.getByRole("combobox", { name: "How bad it is" }).selectOption({ label: "Critical" });
  await look(page);
  await page.getByRole("button", { name: "Send in private" }).click();
  await page.getByRole("link", { name: wrong }).click();
  await expect(page.getByRole("heading", { name: "Who can see this" })).toBeVisible();
  await expect(page.getByText("Everyone who manages foghorn")).toBeVisible();
  await say(page, "The page says who can see it: she can, and whoever manages the repository.");
  const report = new URL(page.url()).pathname;

  await become(otto.cookies);
  await open(page, "code/foghorn/security");
  await say(page, "This is Otto, who works here too. The list is empty for Otto.");
  await expect(page.getByRole("heading", { name: "Private reports" })).toBeVisible();
  await expect(page.getByText(wrong)).toBeHidden();
  await page.goto(report);
  await expect(page.getByText(/no such report/i)).toBeVisible();
  await shot(page, "report-hidden");
  await say(page, "Even the address of the report leads nowhere.");

  await page.context().clearCookies();
  await signIn(page);
  await say(page, "Sam manages the repository, so the report waits for an answer from Sam.");
  await open(page, "inbox");
  await page.getByRole("link", { name: wrong }).first().click();
  await expect(page.getByRole("heading", { name: wrong })).toBeVisible();
  await page.getByRole("textbox", { name: "Write a comment" }).fill("Thank you. We are closing that port today.");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("log").getByText("We are closing that port today.")).toBeVisible();
  await say(page, "They talk on the report itself. Sam lets Otto in, who knows this code.");
  await page.getByRole("button", { name: "Let someone in" }).click();
  await page.getByRole("combobox", { name: "Who can help" }).fill("Otto Brill");
  await page.getByRole("option", { name: "Otto Brill" }).click();
  await page.getByRole("button", { name: "Let in", exact: true }).click();
  await expect(page.getByRole("button", { name: "Take out" })).toBeVisible();
  await shot(page, "report");
  await look(page);

  await become(otto.cookies);
  await page.goto(report);
  await expect(page.getByRole("heading", { name: wrong })).toBeVisible();
  await expect(page.getByText("We are closing that port today.")).toBeVisible();
  await say(page, "Now Otto sees all of it, and can help.");
});

test("a vulnerability is fixed in private, and the queue says only that something is there", { tag: "@film" }, async ({ page, browser, request }) => {
  test.slow();
  const owner = Agent.owner(request);
  await owner.use("code_create", { name: "signalbox", description: "Sets the points and the signals", visibility: "organization" });
  const signalbox = new Project("signalbox");
  signalbox.commit("Set the points", { "points.py": "def set_points(who, to):\n    move(to)\n" });
  signalbox.git("push", "-q", "origin", "main");
  const rosa = await member(browser, "Rosa Lindqvist");
  const wrong = "Anyone can set the points";
  const report = await owner.use("security_report", { repo: "signalbox", title: wrong, description: "`set_points` never asks who you are." });
  await owner.use("queue_pause", { repo: "signalbox", reason: "The line is inspected until noon." });

  await signIn(page);
  const sam = await page.context().cookies();
  await open(page, `code/~reports/${report.id}`);
  await say(page, "A vulnerability was reported in private. A fix on a public branch would tell everyone, so Sam starts it in a private copy.");
  await page.getByRole("button", { name: "Start the fix" }).click();
  await expect(page.getByText(/It becomes visible to everyone who can read signalbox once it merges/)).toBeVisible();
  await shot(page, "fix-started");
  await look(page);
  const copy = (await page.getByRole("link", { name: /^private-fix-/ }).innerText()).trim();
  await page.getByRole("link", { name: copy }).click();
  await expect(page.getByText("A private copy of signalbox, in which a vulnerability is fixed.")).toBeVisible();
  await say(page, "It has the same files and the same rules. Sam fixes the function here.");
  await page.getByRole("link", { name: "points.py" }).click();
  await page.getByRole("link", { name: "Edit", exact: true }).click();
  await page.getByRole("textbox", { name: "Text of points.py" }).click();
  await page.keyboard.press("ControlOrMeta+a");
  await page.keyboard.type("def set_points(who, to):\ncheck(who)\nmove(to)");
  await page.getByRole("textbox", { name: "What this changes" }).fill("Ask who sets the points");
  await look(page);
  await expect(page.getByRole("textbox", { name: "Branch" })).not.toHaveValue("main");
  await page.getByRole("button", { name: "Save as a commit" }).click();
  await page.getByRole("textbox", { name: "What was asked, and what this changes" }).fill("The function did not ask who sets the points.");
  await page.getByRole("button", { name: "Open pull request" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Ask who sets the points" })).toBeVisible();
  const pull = new URL(page.url()).pathname;
  await look(page);
  await page.getByRole("button", { name: "Add to merge queue" }).click();
  await expect(page.getByText(/in the merge queue|In the merge queue|Queued/).first()).toBeVisible();
  await open(page, `code/~reports/${report.id}`);
  await say(page, "Everyone who uses signalbox has to know which version to take. Sam writes that now, while it is still private.");
  await page.getByRole("button", { name: "Write advisory" }).click();
  await page.getByRole("textbox", { name: "What someone could do with it" }).fill("Anyone on the network could send a train onto the wrong track. Until you update, let only the signaller reach the box.");
  await page.getByRole("combobox", { name: "How bad it is" }).selectOption({ label: "Critical" });
  await page.getByRole("combobox", { name: "Where others get it from" }).selectOption("PyPI");
  await page.getByRole("textbox", { name: "Version that fixes it" }).fill("2.4.1");
  await look(page);
  await page.getByRole("button", { name: "Save advisory" }).click();
  await expect(page.getByText("Only those who see this report can read it so far.")).toBeVisible();
  await page.getByRole("button", { name: "Publish with the fix" }).click();
  await look(page);
  await page.getByRole("alertdialog").getByRole("button", { name: "Publish with the fix" }).click();
  await expect(page.getByText(/agreed that this is published in the moment in which the fix merges/)).toBeVisible();
  await shot(page, "advisory-agreed");
  await say(page, "Sam agreed to publish it in the moment in which the fix merges, and not before. The fix waits in the same line as every other change to signalbox. That line is paused right now.");

  await page.context().clearCookies();
  await page.context().addCookies(rosa.cookies);
  await open(page, "queue");
  await page.getByRole("link", { name: "signalbox / main" }).click();
  await expect(page.getByRole("link", { name: "Private entry" })).toBeVisible();
  await say(page, "This is Rosa, who works on signalbox and was told nothing. Rosa sees that something private is in line, and no more.");
  await page.getByRole("link", { name: "Private entry" }).click();
  await expect(page.getByRole("heading", { name: "Private entry" })).toBeVisible();
  await expect(page.getByText("What it merges")).toBeHidden();
  await shot(page, "private-entry");
  await look(page);
  await open(page, "code");
  await expect(page.getByRole("link", { name: "signalbox" }).first()).toBeVisible();
  await expect(page.getByText("private-fix-")).toBeHidden();
  await open(page, "code/signalbox/security");
  await expect(page.getByRole("heading", { name: "Known vulnerabilities" })).toBeVisible();
  await expect(page.getByText(wrong)).toBeHidden();
  await page.goto(pull);
  await expect(page.getByText(/no such pull request/i)).toBeVisible();
  await say(page, "The copy is not in the list of repositories, and the pull request leads nowhere.");

  await owner.use("queue_resume", { repo: "signalbox" });
  await open(page, "code/signalbox/files/points.py");
  await expect(async () => {
    await page.reload();
    await expect(page.locator(".file")).toContainText("check(who)", { timeout: 1000 });
  }).toPass();
  await say(page, "The line goes on, the fix is tested and merges. In that moment everyone who can read signalbox can read it.");
  await look(page);
  await open(page, "code/signalbox/security");
  await page.getByRole("link", { name: wrong }).click();
  await expect(page.getByText("Fixed in 2.4.1")).toBeVisible();
  await say(page, "The advisory is public in the same moment. Rosa reads what is affected, how bad it is, and which version to take.");
  await shot(page, "advisory");
  await look(page);

  await page.context().clearCookies();
  await page.context().addCookies(sam);
  await open(page, `code/~reports/${report.id}`);
  await expect(page.getByText(/^Merged into main as/)).toBeVisible();
  await say(page, "The report says where it was merged. Nothing of it was public a moment too soon.");
  await shot(page, "fixed");
  await look(page);
});

test("a new repository begins with what another one has, and says so first", { tag: "@film" }, async ({ page, request }) => {
  // It keeps the form open for as long as a person would to read it.
  test.slow();
  const boss = Agent.owner(request);
  const { id } = await boss.use("code_create", { name: "tram-stop" });
  const agent = await Agent.at(request, "Conductor", `repo:${id}`);
  const stop = new Project("tram-stop", "Conductor", agent.token);
  const plain = 'name = "Tests"\non = [{ event = "branch.moved" }]\n\n[[steps]]\nid = "test"\nrun = "true"\n';
  const release = `name = "Announce"\non = [{ event = "branch.moved" }]\nmay = { write = ["repo:${id}"] }\n\n[[steps]]\nid = "tell"\nrun = "true"\n`;
  stop.commit("Try something", { "draft.py": "print('not yet')\n" });
  stop.commit("Start the tram stop", {
    "README.md": "# Tram stop\n\nShows when the next tram comes.\n",
    "stop.py": "def next_tram(times, now):\n    return min(t for t in times if t > now)\n",
    ".forge/workflows/tests.toml": plain,
    ".forge/workflows/announce.toml": release,
  });
  stop.git("push", "-q", "origin", "main");

  await signIn(page);
  await say(page, "The next service should start with everything that this one has set up. First, the labels that its tickets use.");
  await open(page, "code/tram-stop/settings");
  await page.getByRole("button", { name: "Edit labels" }).click();
  await page.getByRole("textbox", { name: "Labels for tickets about this repository" }).fill("late: The times shown are wrong.\nscreen: It cannot be read well.");
  await look(page);
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByText("The times shown are wrong.", { exact: true })).toBeVisible();
  await inPerson(page, "code_set_rule", { repo: "tram-stop", rule: { pattern: "main", push: "nobody", approvals: 1 }, reason: "Two people look at every change." });

  await say(page, "New repository from this. Before anything is created, it says what comes along and what stays behind.");
  await page.getByRole("button", { name: "New repository from this" }).click();
  await page.getByRole("textbox", { name: "Name" }).fill("bus-stop");
  const gives = page.getByRole("region", { name: "What comes along" });
  await expect(gives.getByText("5 files, without their history.")).toBeVisible();
  await expect(gives.getByRole("listitem").filter({ hasText: "Tests" })).toContainText("Runs at once");
  await expect(gives.getByRole("listitem").filter({ hasText: "announce" })).toContainText("Waits until a person accepts");
  await expect(gives.getByText("late", { exact: true })).toBeVisible();
  await gives.scrollIntoViewIfNeeded();
  await look(page);
  await shot(page, "template-gives");
  await say(page, "One workflow could change something, so here too it waits until a person accepts it.");
  await page.getByRole("button", { name: "Create repository" }).click();
  await expect(page.getByRole("link", { name: "stop.py" })).toBeVisible();
  await say(page, "The new repository has the same five files, in one commit of its own. The earlier commits stayed behind.");
  await look(page);
  const { items } = await boss.use("code_commits", { repo: "bus-stop" });
  expect(items).toHaveLength(1);

  await page.getByRole("link", { name: "Rules", exact: true }).click();
  await expect(page.getByText("1 approval is needed.")).toBeVisible();
  await say(page, "It has the same rules, from its first change on.");
  await look(page);
  await shot(page, "template-rules");
  const { items: all } = await boss.use("workflows_list", { place: `repo:${(await boss.use("code_repository", { repo: "bus-stop" })).id}` });
  expect(all.map((w: { status: string }) => w.status).sort()).toEqual(["draft", "on"]);
  await open(page, "code/bus-stop/settings");
  await expect(page.getByText("The times shown are wrong.")).toBeVisible();
  await say(page, "And the same labels for its tickets.");
  await look(page);
});

test("where nothing was pushed yet, there is nothing to compare, and the page says so", async ({ page, request }) => {
  await Agent.owner(request).use("code_create", { name: "blank-slate" });
  await signIn(page);
  await open(page, "code/blank-slate/branches");
  await expect(page.getByText("No branches yet")).toBeVisible();
  await expect(page.locator("#main").getByRole("link", { name: "Compare" })).toHaveCount(0);
  await open(page, "code/blank-slate/compare");
  await expect(page.getByText("No commits yet")).toBeVisible();
});
