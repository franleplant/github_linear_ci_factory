import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import type { Page } from "@playwright/test";
import { expect, look, say, test } from "./film";
import { open, org, signIn } from "./product";

/** The ordinary git program, in a folder of its own. */
class Project {
  readonly at = mkdtempSync(join(tmpdir(), "project-"));
  constructor(repo: string) {
    this.git("init", "-q", "-b", "main");
    const url = new URL(process.env.E2E_URL ?? "");
    url.username = "sam";
    url.password = process.env.E2E_TOKEN ?? "";
    this.git("remote", "add", "origin", `${url}git/${org}/${repo}.git`);
  }
  git(...args: string[]): string {
    const env = { ...process.env, GIT_AUTHOR_NAME: "Sam", GIT_AUTHOR_EMAIL: "sam@example.com", GIT_COMMITTER_NAME: "Sam", GIT_COMMITTER_EMAIL: "sam@example.com", GIT_TERMINAL_PROMPT: "0" };
    return execFileSync("git", args, { cwd: this.at, encoding: "utf8", env, stdio: "pipe" }).trim();
  }
  commit(message: string, files: Record<string, string | Buffer>): string {
    for (const [path, text] of Object.entries(files)) {
      mkdirSync(dirname(join(this.at, path)), { recursive: true });
      writeFileSync(join(this.at, path), text);
    }
    this.git("add", "-A");
    this.git("commit", "-q", "-m", message);
    return this.git("rev-parse", "HEAD");
  }
}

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
  await page.getByRole("navigation", { name: "Areas" }).getByRole("link", { name: "Code" }).click();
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
  await look(page);

  await say(page, "Then Sam pushes a branch that tries a payment again when it times out.");
  // A branch with a change, and what it changes.
  project.git("checkout", "-q", "-b", "retry");
  project.commit("Try again when a payment times out", { "src/pay.rs": pay(3) });
  project.git("push", "-q", "origin", "retry");
  await page.getByRole("link", { name: "Branches" }).click();
  await expect(page.getByRole("link", { name: "retry" })).toBeVisible();
  await say(page, "Comparing shows what the branch adds to main.");
  await page.locator(".row", { hasText: "retry" }).getByRole("link", { name: "Compare" }).click();
  await expect(page.getByText("1 commit is only on retry.")).toBeVisible();
  await expect(page.locator('[data-change="added"]').first()).toBeVisible();
  await look(page);
  await shot(page, "compare");

  await page.getByRole("link", { name: "Try again when a payment times out" }).click();
  await expect(page.getByRole("heading", { name: "Try again when a payment times out" })).toBeVisible();
  await look(page);
  await say(page, "Every line can say which commit wrote it, and why.");
  await page.getByRole("link", { name: "Browse files" }).click();
  await expect(page.getByRole("button", { name: "Find a file" })).toBeVisible();
  await page.keyboard.press("f");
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
  await page.getByRole("button", { name: "Save rule" }).click();
  await expect(page.getByText("These checks have to pass on exactly what goes in: test.")).toBeVisible();
  await look(page);
  await shot(page, "rules");
  await page.getByRole("button", { name: "Add a rule" }).click();
  await page.getByRole("textbox", { name: "Branches" }).fill("release/*");
  await page.getByRole("combobox", { name: "Evidence" }).selectOption({ label: "Tested" });
  await page.getByRole("checkbox", { name: "Critical code" }).check();
  await page.getByRole("checkbox", { name: "Stored data" }).check();
  await look(page);
  await shot(page, "rule-evidence");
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
