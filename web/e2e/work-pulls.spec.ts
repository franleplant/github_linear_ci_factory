import type { APIRequestContext, Page } from "@playwright/test";
import { expect, look, say, test } from "./film";
import { Project } from "./git";
import { Code, Machine } from "./machine";
import { member } from "./person";
import { asSam, Agent, goTo, open } from "./product";
import { claims, shop as proved } from "./shop";

const shot = (page: Page, name: string) => page.screenshot({ path: `../evidence-out/pulls-${name}.png` });

const cart = (fixed: boolean) => `import { type Price, add, show } from "./${fixed ? "money" : "util"}";

export type Item = { name: string; price: Price; count: number };

/** What is in the cart, and what it costs. */
export class Cart {
  private items: Item[] = [];

  put(item: Item): void {
    const same = this.items.find((x) => x.name === item.name${fixed ? "" : " && x.price === item.price"});
    if (same) same.count += item.count;
    else this.items.push(item);
  }

  total(): Price {
    return this.items.reduce((sum, x) => add(sum, x.price * x.count), 0);
  }

  receipt(): string {
    return this.items.map((x) => \`\${x.count} \${x.name} \${show(x.price)}\`).join("\\n");
  }
}
`;
const money = `/** In cents, so that nothing is lost to rounding. */
export type Price = number;

export function add(a: Price, b: Price): Price {
  return a + b;
}

export function show(price: Price): string {
  return (price / 100).toFixed(2);
}
`;
const util = `export function words(text: string): string[] {
  return text.split(" ").filter((w) => w !== "");
}
`;
const spec = (more: string) => `import { test } from "node:test";
import { Cart } from "../src/cart";

test("the same thing twice is one line", () => {
  const cart = new Cart();
  cart.put({ name: "Tea", price: 300, count: 1 });
  cart.put({ name: "Tea", price: ${more}, count: 1 });
  assert.equal(cart.receipt().split("\\n").length, 1);
});
`;
const lock = (version: string) => `{\n  "name": "shop",\n${Array.from({ length: 60 }, (_, i) => `  "package-${i}": "${version}.${i}"`).join(",\n")}\n}\n`;

let ana: Awaited<ReturnType<typeof member>>;
let priya: typeof ana;
test.beforeAll(async ({ browser }) => {
  ana = await member(browser, "Ana Ruiz");
  priya = await member(browser, "Priya Nair");
});
test.beforeEach(({ context }) => context.addCookies(ana.cookies));

type Shop = { boss: Agent; lin: Agent; repo: string; main: Project; own: Project };
/** A repository where changes need an approval and settled comments, and an agent who can push to it. */
async function shop(request: APIRequestContext, name: string, more: Record<string, string> = {}): Promise<Shop> {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Core", handle: "core" }).catch(() => undefined);
  const lin = await Agent.join(request, `Lin ${name}`, "core");
  const repo = (await boss.use("code_create", { name })).id;
  await boss.use("access_give", { place: `repo:${repo}`, to: { member: lin.id }, level: "write" });
  await boss.use("access_give", { place: `repo:${repo}`, to: { member: ana.id }, level: "write" });
  await boss.use("access_give", { place: "team:core", to: { member: ana.id }, level: "manage" });
  const main = new Project(name);
  main.commit("Start the shop", { "src/cart.ts": cart(false), "src/util.ts": money + "\n" + util, "test/cart.test.ts": spec("300"), "package-lock.json": lock("1.0"), "README.md": "# Shop\n", ...more });
  main.git("push", "-q", "origin", "main");
  await asSam(request, "code_set_rule", { repo, rule: { pattern: "main", push: "nobody", approvals: 1, review: { threads: true } }, reason: "Someone else looks at every change." });
  const own = new Project(name, "Lin", lin.token);
  own.git("fetch", "-q", "origin");
  own.git("reset", "-q", "--hard", "origin/main");
  return { boss, lin, repo, main, own };
}


const tab = (page: Page, name: string) => page.getByRole("navigation", { name: "Parts of the pull request" }).getByRole("link", { name });
const file = (page: Page, path: string) => page.locator(`details[id="file-${path}"]`);

test("an agent proposes a change, a person judges it, and it merges by itself", { tag: "@film" }, async ({ page, request }) => {
  const { boss, lin, repo, own } = await shop(request, "bazaar");
  const ticket = await boss.use("tickets_create", { team: "core", title: "The cart shows the same tea twice after its price changed" });
  own.git("checkout", "-q", "-b", "one-line");
  own.commit("Keep one line for each thing in the cart", {
    "src/cart.ts": cart(true),
    "src/money.ts": money,
    "src/util.ts": util,
    "test/cart.test.ts": spec("350"),
    "package-lock.json": lock("1.1"),
  });
  own.git("push", "-q", "origin", "one-line");
  const { pull } = await lin.use("pulls_create", {
    unsure: {},
    repo,
    branch: "one-line",
    title: "Keep one line for each thing in the cart",
    description: "When a price changed while something was in the cart, adding it again made a second line. Now the name alone decides, and the first price stays.\n\nPrices have a file of their own, because the receipt will need them too.",
    closes: [ticket.id],
  });
  await lin.use("pulls_comment", { pull: pull.id, topic: "coverage", text: "Coverage went from 81% to 84%." });
  await lin.use("pulls_comment", { pull: pull.id, topic: "size", text: "The page is 1.2 kB larger." });

  await open(page, "tickets");
  await say(page, "Lin, an agent, proposes a change. Ana decides whether it goes in.");
  await goTo(page, "Pull requests");
  // The list says already what it waits for.
  const row = page.getByRole("listitem").filter({ hasText: "Keep one line for each thing in the cart" });
  await expect(row).toContainText("Needs 1 more approval");
  await shot(page, "list");
  await page.getByRole("link", { name: "Keep one line for each thing in the cart" }).click();
  await expect(page.getByRole("heading", { name: "What it is for" })).toBeVisible();
  await say(page, "First comes what it is for. At the side is what it still needs, and from whom.");
  await expect(page.locator("#needed")).toContainText("Needs 1 more approval");
  await shot(page, "evidence");
  await tab(page, "Conversation").click();
  await say(page, "What programs report is folded into one line, below what people say.");
  await expect(page.getByText("2 comments")).toBeVisible();
  await shot(page, "conversation");

  await tab(page, "Code").click();
  await say(page, "In the code, moved lines are striped, so that they are not read twice. Files that programs write are folded.");
  await expect(file(page, "src/util.ts")).toContainText("Moved to src/money.ts");
  await expect(page.getByText("1 file written by a program")).toBeVisible();
  await shot(page, "code");
  await page.getByRole("button", { name: "Side by side" }).click();
  await expect(page.locator(".code-pair").first()).toBeVisible();
  await page.screenshot({ path: "../evidence-out/pulls-split.png", fullPage: true });
  await page.getByRole("button", { name: "Side by side" }).click();
  await file(page, "src/util.ts").getByRole("checkbox", { name: "Viewed" }).click();
  await file(page, "src/money.ts").getByRole("checkbox", { name: "Viewed" }).click();
  await say(page, "Files already read are ticked off, and open again if they change.");
  await expect(page.getByText("2 of 4 viewed")).toBeVisible();

  await say(page, "Ana does not agree with one line, and writes what should be there instead.");
  await file(page, "src/cart.ts").getByRole("button", { name: "Line 10" }).last().click();
  await page.getByRole("textbox", { name: "Comment" }).fill("Tea and tea with a capital are the same thing.");
  await page.getByRole("button", { name: "Suggest a change" }).click();
  await page.getByRole("textbox", { name: "What should be there instead" }).fill("    const same = this.items.find((x) => x.name.toLowerCase() === item.name.toLowerCase());\n");
  await shot(page, "suggesting");
  await page.getByRole("button", { name: "Add to your review" }).click();
  const suggested = page.getByRole("article", { name: "Comment that is not sent yet" });
  await expect(suggested).toContainText("Suggests this instead");
  await shot(page, "suggestion");
  await say(page, "Lin hears of it once, together with her review. She asks for changes, and the pull request goes back.");
  await page.getByRole("button", { name: "Request changes" }).click();
  await page.getByRole("textbox", { name: "What has to change" }).fill("Names should match whatever their case is.");
  await shot(page, "request-changes");
  await page.getByRole("dialog").getByRole("button", { name: "Request changes" }).click();
  await expect(page.getByText("Needs work").first()).toBeVisible();

  await say(page, "Lin takes the suggestion and adds a test. The page follows by itself.");
  const { threads } = await lin.use("pulls_threads", { pull: pull.id });
  const mine = threads.find((x: { suggestion?: string }) => x.suggestion != null);
  await lin.use("pulls_apply_suggestions", { pull: pull.id, head: pull.head, threads: [mine.id] });
  own.git("pull", "-q", "origin", "one-line");
  own.commit("Test names in another case", { "test/cart.test.ts": spec("350").replace('name: "Tea", price: 350', 'name: "tea", price: 350') });
  own.git("push", "-q", "origin", "one-line");
  await expect(page.getByRole("button", { name: "All changes" })).toBeVisible();
  await look(page);
  await page.getByRole("button", { name: "All changes" }).click();
  await page.getByRole("menuitem", { name: /Since your review/ }).click();
  await say(page, "Ana sees only what changed since the review.");
  await expect(file(page, "src/cart.ts")).toBeVisible();
  await expect(file(page, "src/util.ts")).toHaveCount(0);
  await shot(page, "since");

  await say(page, "It may merge as soon as nothing is missing.");
  await page.getByRole("button", { name: "Details" }).click();
  await page.getByRole("button", { name: "Merge when ready" }).click();
  await expect(page.getByText("Merges when ready").first()).toBeVisible();
  await say(page, "Ana's approval was the last thing, so it merges by itself.");
  await page.getByRole("button", { name: "Approve" }).first().click();
  await page.getByRole("dialog").getByRole("button", { name: "Approve" }).click();
  await expect(page.getByText("Merged").first()).toBeVisible();
  await tab(page, "Evidence").click();
  await say(page, "The pull request keeps why it merged: who approved, and which rules were met.");
  await expect(page.getByRole("heading", { name: "Why it merged" })).toBeVisible();
  await shot(page, "merged");
  await tab(page, "History").click();
  await say(page, "The history has every version, commit and decision.");
  await expect(page.getByText("It merged by itself")).toBeVisible();
  await page.screenshot({ path: "../evidence-out/pulls-history.png", fullPage: true });

  await say(page, "If it turns out to be wrong, one action proposes to take it back.");
  await page.getByRole("button", { name: "Revert" }).click();
  await page.getByRole("textbox", { name: "Why it has to go" }).fill("The receipt shows the old price.");
  await page.getByRole("dialog").getByRole("button", { name: "Revert" }).click();
  await expect(page.getByRole("heading", { level: 1, name: /Revert/ })).toBeVisible();
  await expect(page.getByText("Takes back").first()).toBeVisible();
  await expect(page.getByRole("link", { name: "What showed that it worked" })).toHaveAttribute("href", new RegExp(`/pulls/${pull.id}$`));
  await shot(page, "revert");
});

test("pull requests build on each other, and conflicts are settled in the browser", { tag: "@film" }, async ({ page, request }) => {
  const { boss, lin, repo, main, own } = await shop(request, "stall-front");
  own.git("checkout", "-q", "-b", "prices");
  own.commit("Give prices a file of their own", { "src/cart.ts": cart(false).replace("./util", "./money"), "src/money.ts": money, "src/util.ts": util });
  own.git("checkout", "-q", "-b", "receipt");
  own.commit("Put the total on the receipt", { "src/cart.ts": cart(false).replace("./util", "./money").replace("  receipt(): string {", "  /** What to pay in all. */\n  bill(): string {\n    return `Total ${show(this.total())}`;\n  }\n\n  receipt(): string {") });
  own.git("push", "-q", "origin", "prices", "receipt");
  const low = (await lin.use("pulls_create", { unsure: {}, repo, branch: "prices", title: "Give prices a file of their own", description: "The receipt needs them without the rest." })).pull;
  const high = (await lin.use("pulls_create", { unsure: {}, repo, branch: "receipt", into: "prices", title: "Put the total on the receipt", description: "People asked what they paid in all." })).pull;

  await open(page, `pulls/${high.id}`);
  await say(page, "This pull request builds on another one. The stack at the side shows the order.");
  await expect(page.getByRole("heading", { name: "Stack" })).toBeVisible();
  await shot(page, "stack");
  await tab(page, "Code").click();
  await say(page, "Its code is only what it adds, not what the one below did.");
  await expect(page.getByText("Only what this one adds.")).toBeVisible();
  await expect(file(page, "src/money.ts")).toHaveCount(0);
  await shot(page, "stack-code");

  await say(page, "Meanwhile someone changes the same line on the main branch.");
  main.git("checkout", "-q", "-b", "names");
  main.commit("Name the money helpers", { "src/cart.ts": cart(false).replace("add, show }", "add, show as shown }").replace("show(x.price)", "shown(x.price)") });
  main.git("push", "-q", "origin", "names");
  const other = (await boss.use("pulls_create", { unsure: {}, repo, branch: "names", title: "Name the money helpers", description: "One of them is easy to confuse." })).pull;
  expect((await page.request.post("/api/v1/acme/pulls.approve", { data: { pull: other.id, head: other.head, text: "" } })).ok()).toBe(true);
  await boss.use("pulls_merge", { pull: other.id, head: other.head });
  await open(page, `pulls/${low.id}`);
  await expect(page.locator("#needed")).toContainText(/conflict/i);
  await shot(page, "conflicting");
  await say(page, "The pull request says so by itself, and who has to act.");
  await page.getByRole("link", { name: "Settle conflicts" }).click();
  await say(page, "Both versions are side by side. Ana writes what is right.");
  await expect(page.getByRole("group", { name: "Place 1 in src/cart.ts" })).toBeVisible();
  await page.screenshot({ path: "../evidence-out/pulls-conflicts.png", fullPage: true });
  await page.getByRole("button", { name: "Write it yourself" }).click();
  await page.getByRole("textbox", { name: "What should be here" }).fill('import { type Price, add, show as shown } from "./money";');
  await page.screenshot({ path: "../evidence-out/pulls-settling.png", fullPage: true });
  await page.getByRole("button", { name: "Settle conflicts" }).click();
  await expect(page.locator("#needed")).not.toContainText(/conflict/i);
  await say(page, "It is one commit, and the pull request can go on.");
  await shot(page, "settled");
});

test("an agent is asked to settle a comment, and comes back with a commit", { tag: "@film" }, async ({ page, request }) => {
  const { lin, repo, own } = await shop(request, "market");
  own.git("checkout", "-q", "-b", "count");
  own.commit("Count what is in the cart", { "src/cart.ts": cart(false).replace("  total(): Price {", "  count(): number {\n    return this.items.length;\n  }\n\n  total(): Price {") });
  own.git("push", "-q", "origin", "count");
  const { pull } = await lin.use("pulls_create", { unsure: {}, repo, branch: "count", title: "Count what is in the cart", description: "The button shows how many things are in the cart." });
  await open(page, `pulls/${pull.id}/conversation`);
  await say(page, "Ana finds something wrong, and says it.");
  await page.getByRole("textbox", { name: "Add a comment" }).fill("Two teas are two things. This counts them as one.");
  await page.getByRole("button", { name: "Comment", exact: true }).click();
  const said = page.getByRole("article", { name: "Comment" });
  await expect(said).toContainText("Two teas are two things");
  await say(page, "Next to every comment, she can hand it to an agent.");
  await said.getByRole("button", { name: "Ask an agent" }).click();
  await shot(page, "hand-over");
  await page.getByRole("dialog").getByRole("button", { name: "Ask" }).click();
  await expect(page.getByText("Asked", { exact: true })).toBeVisible();
  await say(page, "Lin works on it, and answers with a commit.");
  own.commit("Count every piece", { "src/cart.ts": cart(false).replace("  total(): Price {", "  count(): number {\n    return this.items.reduce((n, x) => n + x.count, 0);\n  }\n\n  total(): Price {") });
  own.git("push", "-q", "origin", "count");
  await expect(page.getByText("Answered with new commits")).toBeVisible();
  await shot(page, "answered");
  await page.getByRole("link", { name: "See what it changed" }).click();
  await expect(file(page, "src/cart.ts")).toBeVisible();
  await say(page, "One link shows exactly what the agent changed.");
  await shot(page, "answer-code");
});

test("a person opens a pull request, and the team shares out who reviews it", { tag: "@film" }, async ({ page, request }) => {
  const { boss, repo, main } = await shop(request, "corner");
  // With one repository there is nothing to choose.
  const other = (await boss.use("code_create", { name: "stockroom" })).id;
  await boss.use("access_give", { place: `repo:${other}`, to: { member: ana.id }, level: "write" });
  await boss.use("access_add_to_team", { team: "core", member: priya.id });
  await boss.use("access_give", { place: `repo:${repo}`, to: { member: priya.id }, level: "write" });
  await open(page, "members/t/core");
  await say(page, "The Core team decides how it shares reviews.");
  await expect(page.getByRole("heading", { name: "Reviews" })).toBeVisible();
  await page.getByRole("button", { name: "Share reviews in a team" }).click();
  await page.getByRole("combobox", { name: "When the team is asked for a review" }).selectOption("1");
  await shot(page, "team-form");
  await page.getByRole("dialog").getByRole("button", { name: "Save" }).click();
  await say(page, "From now on, each review goes to whoever has the fewest waiting.");
  await expect(page.getByText("Each review goes to 1 member")).toBeVisible();
  await shot(page, "team");

  main.git("checkout", "-q", "-b", "greeting");
  main.commit("Say hello on the first page", { "README.md": "# Shop\n\nHello, and welcome.\n" });
  main.git("push", "-q", "origin", "greeting");
  await open(page, "pulls");
  await say(page, "Ana proposes a branch that was just pushed.");
  await page.getByRole("link", { name: "New pull request" }).click();
  await page.locator(".from-to button.button").first().click();
  await page.getByRole("menuitem", { name: "corner" }).click();
  await page.getByRole("combobox", { name: "Branch with the change" }).fill("greet");
  await page.getByRole("option", { name: "greeting" }).click();
  await expect(page.getByText("Brings 1 commit")).toBeVisible();
  await page.getByRole("textbox", { name: "Title" }).fill("Say hello on the first page");
  await say(page, "She says what it is for, in plain words.");
  await page.getByRole("textbox", { name: "What was asked, and what this changes" }).fill("New visitors asked where they were. The first page greets them now.");
  await shot(page, "new");
  await page.getByRole("button", { name: "Open pull request" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Say hello on the first page" })).toBeVisible();
  await say(page, "She asks the team, and Priya gets it.");
  await page.getByRole("combobox", { name: "Ask someone" }).fill("Core");
  await page.getByRole("option", { name: /Core/ }).click();
  await expect(page.getByRole("listitem").filter({ hasText: "Priya Nair" }).filter({ hasText: "Waiting" })).toBeVisible();
  await shot(page, "asked");
});

test("a change is proposed from a copy of the repository", async ({ page, request }) => {
  const { boss, repo, main } = await shop(request, "original");
  const copy = (await boss.use("code_create", { name: "my-copy" })).id;
  await boss.use("access_give", { place: `repo:${copy}`, to: { member: ana.id }, level: "write" });
  const mine = new Project("my-copy");
  mine.git("pull", "-q", main.at, "main");
  mine.git("push", "-q", "origin", "main");
  mine.git("checkout", "-q", "-b", "greeting");
  const head = mine.commit("Say hello", { "README.md": "# Shop\n\nHello.\n" });
  mine.git("push", "-q", "origin", "greeting");
  await open(page, "pulls/new?repo=original&from=my-copy&branch=greeting");
  await expect(page.getByText("From my-copy")).toBeVisible();
  await page.getByRole("textbox", { name: "Title" }).fill("Say hello");
  await page.getByRole("textbox", { name: "What was asked, and what this changes" }).fill("New visitors asked where they were.");
  await shot(page, "from-copy");
  await page.getByRole("button", { name: "Open pull request" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Say hello" })).toBeVisible();
  const { items } = await boss.use("pulls_list", { repo });
  expect(items.map((x: { pull: { from: object; head: string } }) => [x.pull.from, x.pull.head])).toEqual([[{ repo: copy, branch: "greeting" }, head]]);
  // A copy that does not exist is not taken for the repository itself.
  await open(page, "pulls/new?repo=original&from=nobodys&branch=greeting");
  await expect(page.getByText("That copy cannot be seen")).toBeVisible();
  await expect(page.getByRole("button", { name: "Open pull request" })).toHaveCount(0);
});

test("a branch that nobody proposed yet is offered, and its commit gives the title", async ({ page, request }) => {
  const { own, repo, boss } = await shop(request, "tea-corner");
  await boss.use("access_give", { place: `repo:${repo}`, to: { member: ana.id }, level: "write" });
  own.git("checkout", "-q", "-b", "opening-hours", "main");
  own.commit("Say when the shop is open", { "README.md": "# Shop\n\nOpen from nine.\n" });
  own.git("push", "-q", "origin", "opening-hours");
  await open(page, "pulls/new?repo=tea-corner");
  const offered = page.locator(".branches-waiting");
  await expect(offered.getByRole("button")).toHaveCount(1);
  await shot(page, "branches");
  await offered.getByRole("button", { name: /opening-hours/ }).click();
  await expect(page.getByRole("textbox", { name: "Title" })).toHaveValue("Say when the shop is open");
  await page.getByRole("textbox", { name: "What was asked, and what this changes" }).fill("People came when nobody was there.");
  await page.getByRole("button", { name: "Open pull request" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Say when the shop is open" })).toBeVisible();
  // It has one now, so it is not offered again.
  await open(page, "pulls/new?repo=tea-corner");
  await expect(page.getByText("Which branch has the change?")).toBeVisible();
});

test("a repository says what every pull request has to tell, and the form asks for it", { tag: "@film" }, async ({ page, request }) => {
  const { own, repo, boss } = await shop(request, "brass-band", {
    ".forge/pull-requests/music.md": "# Change to the music\nFor anything that the audience hears.\n\n## What changes (required)\nIn plain words, for someone who does not read notes.\n\n## How to undo it\n",
    ".forge/pull-requests/texts.md": "# Only texts\n\n## Who read it (required)\n",
  });
  await boss.use("access_give", { place: `repo:${repo}`, to: { member: ana.id }, level: "write" });
  own.git("checkout", "-q", "-b", "slower-march", "main");
  own.commit("Play the march slower", { "README.md": "# Shop\n\nAt 96 beats.\n" });
  own.git("push", "-q", "origin", "slower-march");
  await open(page, "code/brass-band/rules");
  const said = page.locator("section").filter({ has: page.getByRole("heading", { name: "What pull requests say" }) });
  await said.scrollIntoViewIfNeeded();
  await expect(said.getByText("Has to be filled in")).toHaveCount(2);
  await say(page, "This repository says what every pull request has to tell, for people and agents alike. It is a file next to the code.");
  await shot(page, "templates");
  await look(page);
  await open(page, "pulls/new?repo=brass-band&branch=slower-march");
  await say(page, "Ana proposes a change, and the form asks for exactly those parts.");
  await expect(page.getByRole("textbox", { name: "How to undo it" })).toBeVisible();
  await page.getByRole("combobox", { name: "What kind of change it is" }).selectOption({ label: "Only texts" });
  await expect(page.getByRole("textbox", { name: "Who read it" })).toBeVisible();
  await page.getByRole("combobox", { name: "What kind of change it is" }).selectOption({ label: "Change to the music" });
  // Nothing is sent as long as a part is empty.
  await page.getByRole("button", { name: "Open pull request" }).click();
  await expect(page.getByRole("textbox", { name: "What changes" })).toBeFocused();
  await page.getByRole("textbox", { name: "What changes" }).fill("The march is played at 96 beats, because the parade kept falling behind.");
  await page.getByRole("textbox", { name: "How to undo it" }).fill("Take this change back. Nothing else depends on it.");
  // The branch looks as if it were named after a ticket. There is none, and that is asked again
  // whenever something happens elsewhere. What she typed stays.
  const again = page.waitForResponse((r) => r.request().postData()?.includes("slower") === true || r.url().includes("slower"));
  await boss.use("tickets_create", { team: "core", title: "Polish the big drum", unrelated: true });
  await again;
  await expect(page.getByRole("textbox", { name: "How to undo it" })).toHaveValue("Take this change back. Nothing else depends on it.");
  await shot(page, "template-filled");
  await look(page);
  await page.getByRole("button", { name: "Open pull request" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Play the march slower" })).toBeVisible();
  await tab(page, "Conversation").click();
  await expect(page.getByRole("heading", { name: "How to undo it" })).toBeVisible();
  await say(page, "Whoever judges it finds each part under its heading.");
  await shot(page, "template-shown");
  await look(page);
});

test("critical code comes first with its reason, and its owners are asked", { tag: "@film" }, async ({ page, request }) => {
  const { boss, main, repo } = await shop(request, "fruit-stand", {
    ".forge/critical": "src/cart.ts#total -- It decides what people pay.\n",
    ".forge/owners": "src/cart.ts @core\n",
  });
  await boss.use("access_add_to_team", { team: "core", member: priya.id });
  await boss.use("pulls_set_team_reviews", { team: "core", each: 1, skip: [ana.id] });
  await boss.use("access_give", { place: `repo:${repo}`, to: { member: priya.id }, level: "write" });
  main.git("checkout", "-q", "-b", "discount");
  const more = Array.from({ length: 40 }, (_, i) => `export const step${i} = ${i};`).join("\n");
  main.commit("Take a tenth off", { "src/cart.ts": cart(false).replace("x.price * x.count), 0)", "x.price * x.count), 0) * 0.9"), "src/steps.ts": `${more}\n` });
  main.git("push", "-q", "origin", "discount");
  const { pull } = await boss.use("pulls_create", { unsure: {}, repo: "fruit-stand", branch: "discount", title: "Take a tenth off", description: "For the opening week." });

  await open(page, `pulls/${pull.id}`);
  await say(page, "This change touches the total that people pay. The team Core owns that code, so it was asked by itself, and gave the review to Priya.");
  const priyas = page.getByRole("listitem").filter({ hasText: "Priya Nair" });
  await expect(priyas.getByText("owns some of these files")).toBeVisible();
  await tab(page, "Code").click();
  // Once in the list of files, and once above the lines themselves.
  await expect(page.getByRole("navigation", { name: "Changed files" }).getByRole("heading", { name: "Critical code" })).toBeVisible();
  await expect(page.getByRole("heading", { name: "Critical code", level: 2 }).last()).toBeVisible();
  await say(page, "The critical lines come first, before a much larger file, with the reason why they are critical.");
  await expect(page.locator("details.change").first()).toHaveAttribute("id", "file-src/cart.ts");
  await expect(file(page, "src/cart.ts").getByText("total is critical: It decides what people pay.")).toBeVisible();
  // Only the marked lines have the mark beside them.
  const marked = file(page, "src/cart.ts").locator('.code-line[data-marked="true"]');
  await expect(marked.filter({ hasText: "* 0.9" })).toHaveCount(1);
  await expect(marked.filter({ hasText: "receipt" })).toHaveCount(0);
  await look(page);
  await shot(page, "critical");
});

test("the evidence a reviewer had seen is kept, and what counts since is told apart", { tag: "@film" }, async ({ page, request }) => {
  const made = await proved(page, request, "refund-desk");
  await made.boss.use("access_give", { place: `repo:${made.shop.repo}`, to: { member: ana.id }, level: "manage" });
  const first = made.shop.push("first", "refund-a-part", "Give back a part of an order");
  const { pull } = await made.shop.ada.use("pulls_create", { unsure: {}, repo: made.shop.repo, branch: "refund-a-part", title: "Give back a part of an order", description: "Customers often return one thing out of several." });
  await claims(made, `pull:${pull.id}`);
  await made.shop.submit("first", first);

  await open(page, `pulls/${pull.id}`);
  await say(page, "A pull request opens on what it claims, and on what shows that this is true. One claim fails.");
  // Evidence comes first, with what the pull request itself knows around it, each once.
  await expect(page.getByText("1 of 6 claims is failing on this version.")).toBeVisible();
  await expect(page.getByRole("heading", { name: "What it is for" })).toHaveCount(1);
  await expect(page.getByText("Customers often return one thing out of several.")).toHaveCount(1);
  await expect(page.getByRole("heading", { name: "From people" })).toHaveCount(0);

  await say(page, "Ana asks for changes. The review keeps which evidence was there.");
  await page.getByRole("button", { name: "Request changes" }).click();
  await page.getByRole("dialog").getByRole("textbox").fill("Two clerks can give back too much. See the failing claim.");
  await page.getByRole("dialog").getByRole("button", { name: "Request changes" }).click();
  await expect(page.getByRole("heading", { name: "From people" })).toHaveCount(1);
  // The order of EV-1, now that someone wrote something.
  const parts = page.locator(".evidence > section > header, .evidence > section > h2, .evidence > details > summary");
  await expect(parts).toHaveText([/checks? weakened/, /^What it is for/, /^Claims/, /^Before and after/, /^Critical code/, /^Impact/, /^From people/, /^Everything else/]);
  const review = page.getByRole("article", { name: "Review" }).first();
  await expect(review.getByText(/items of evidence counted then/)).toBeVisible();
  await expect(review.getByText(/that did not then/)).toHaveCount(0);
  await review.scrollIntoViewIfNeeded();
  await say(page, "The agent fixes it, and the checks run again.");
  await made.shop.submit("second", made.shop.push("second", "refund-a-part", "Read and pay out in one step"));
  await expect(page.getByText("5 of 6 claims are supported on this version")).toBeVisible();
  await expect(review.getByText(/items count now that did not then/)).toBeVisible();
  await review.scrollIntoViewIfNeeded();
  await say(page, "Ana sees what counted before, and how much is new since then.");
  await review.getByText(/items of evidence counted then/).click();
  await expect(review.getByRole("link", { name: /never_more_than/ }).first()).toBeVisible();
  await review.scrollIntoViewIfNeeded();
  await look(page);
  await shot(page, "seen");
});

const checks = `
name = "Test"
about = "Counts the drawers."
on = [{ event = "pull.tried" }]
[[steps]]
id = "test"
run = "sh check.sh"
check = "test"
`;

test("a failed check, missing evidence and conflicts are handed to an agent", async ({ page, request }) => {
  const boss = Agent.owner(request);
  const code = await Code.create(boss, "cash-drawer", { "drawers.txt": "coins\n", "open.sh": "for x in *.txt; do\n  cat $x\ndone\n", "check.sh": "grep -q notes drawers.txt || { echo 'Nowhere to put notes.'; exit 1; }\n" });
  const place = `repo:${code.id}`;
  const kim = await Agent.at(request, "Kim", place);
  await boss.use("access_give", { place, to: { member: ana.id }, level: "manage" });
  await asSam(request, "code_set_rule", { repo: code.id, rule: { pattern: "main", checks: ["test"], evidence: [{ paths: ["*.txt"], at_least: "tested" }], bypass: [{ member: ana.id }] }, reason: "Prices have to be proved." });
  await asSam(request, "workflows_turn_on", { workflow: (await boss.use("workflows_save", { place, text: checks })).id });
  const machine = await Machine.attach(boss, code);
  const own = new Project("cash-drawer", "Kim", kim.token);
  own.git("fetch", "-q", "origin");
  own.git("checkout", "-q", "-b", "cards", "origin/main");
  // One file with a change that matters, and one where only spaces differ.
  own.commit("Take cards", { "about.md": "The till takes cards.\n", "drawers.txt": "coins\ncards\n", "open.sh": "for x in *.txt; do\n    cat $x\ndone\n" });
  own.git("push", "-q", "origin", "cards");
  const { pull } = await kim.use("pulls_create", { unsure: {}, repo: code.id, branch: "cards", title: "Take cards at the till", description: "Many people carry nothing else." });

  await open(page, `pulls/${pull.id}/code`);
  const before = file(page, "open.sh");
  if (!(await before.evaluate((e: HTMLDetailsElement) => e.open))) await before.locator("summary").click();
  await expect(before).toContainText("cat $x");
  await page.getByRole("button", { name: "Ignore spaces" }).click();
  await expect(before).toContainText("Only spaces changed.");
  const paths = () => page.locator("details.change").evaluateAll((all) => all.map((e) => e.id));
  expect((await paths())[0]).toBe("file-open.sh");
  await page.getByRole("button", { name: "Most important first" }).click();
  await page.getByRole("menuitem", { name: "By path" }).click();
  await expect.poll(paths).toEqual(["file-about.md", "file-drawers.txt", "file-open.sh"]);

  expect(await machine.work()).toBe(false);
  await tab(page, "Runs").click();
  const check = page.getByRole("list", { name: "Checks" }).getByRole("listitem").filter({ hasText: "Failed" });
  await expect(check).toContainText("Required");
  await shot(page, "check-failed");
  const ask = async (note: string) => {
    const dialog = page.getByRole("dialog");
    await dialog.getByRole("combobox", { name: "Agent" }).selectOption({ label: "Kim" });
    await dialog.getByRole("textbox", { name: "Anything it should know" }).fill(note);
    await dialog.getByRole("button", { name: "Ask" }).click();
    await expect(dialog).toHaveCount(0);
  };
  await check.getByRole("button", { name: "Ask an agent" }).click();
  await ask("Somebody still pays in notes.");
  const needed = (what: RegExp) => page.locator("#needed > li").filter({ hasText: what });
  await needed(/evidence|shows/i).getByRole("button", { name: "Ask an agent" }).click();
  await ask("A test is enough.");
  const { requests } = await kim.use("pulls_requests", { pull: pull.id });
  expect(requests.map((r: { about: object; state: string }) => [Object.keys(r.about)[0], r.state]).sort()).toEqual([["check", "asked"], ["evidence", "asked"]]);

  own.commit("Keep notes too", { "drawers.txt": "coins\ncards\nnotes\n" });
  own.git("push", "-q", "origin", "cards");
  await expect(page.getByText("Answered with new commits")).toHaveCount(2);
  expect(await machine.work()).toBe(true);
  await expect(page.getByRole("list", { name: "Checks" }).getByRole("listitem").filter({ hasText: "Passed" })).toContainText("Required");
  await shot(page, "check-passed");
  // Meanwhile the same line changes on main.
  code.push("coupons", { "drawers.txt": "coins\ncoupons\nnotes\n" }, "Take coupons");
  const other = (await boss.use("pulls_create", { unsure: {}, repo: code.id, branch: "coupons", title: "Take coupons", description: "From the paper." })).pull;
  expect(await machine.work()).toBe(true);
  // Nothing shows that coupons work, so only a person whom the rules name can let it through.
  const merged = await page.request.post("/api/v1/acme/pulls.merge", { data: { pull: other.id, head: other.head, bypass: "The till has to open." } });
  expect(merged.ok(), await merged.text()).toBe(true);
  await needed(/conflict/i).getByRole("button", { name: "Ask an agent" }).click();
  await ask("Keep both.");
  await expect(page.getByText("Asked", { exact: true })).toHaveCount(1);
});

test("the title and what is missing stay in view, also on a phone", async ({ page, request }) => {
  const { lin, repo, own } = await shop(request, "long-read");
  own.git("checkout", "-q", "-b", "list");
  own.commit("List what we sell", { "list.md": Array.from({ length: 200 }, (_, i) => `- Tea number ${i}\n`).join("") });
  own.git("push", "-q", "origin", "list");
  const { pull } = await lin.use("pulls_create", { unsure: {}, repo, branch: "list", title: "List everything we sell", description: "Any list will do." });
  await open(page, `pulls/${pull.id}/code`);
  await expect(file(page, "list.md")).toContainText("Tea number 150");
  const top = async (what: ReturnType<Page["locator"]>) => {
    await page.evaluate(() => window.scrollTo(0, 2500));
    await expect(what.getByText("List everything we sell")).toBeInViewport();
    await expect(what.getByText("Lin long-read")).toBeInViewport();
    await expect(what.getByText("In review")).toBeInViewport();
    await expect(what.getByText("Needs 1 more approval")).toBeInViewport();
  };
  await top(page.locator(".slim"));
  await page.setViewportSize({ width: 390, height: 844 });
  await top(page.locator(".slim"));
  await shot(page, "phone-read");
});

test("work on the same code is noticed before it conflicts, and settled once", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Gondola", handle: "gondola" });
  await boss.use("access_give", { place: "team:gondola", to: { member: ana.id }, level: "write" });
  const { id: repo } = await boss.use("code_create", { name: "gondola" });
  const [prices, totals] = [
    await boss.use("tickets_create", { team: "gondola", title: "Children travel at half price", unrelated: true }),
    await boss.use("tickets_create", { team: "gondola", title: "Show the total in euros", unrelated: true }),
  ];
  const code = (lines: string[]) => ({ "fares.ts": ["export function fare(adults: number, children: number) {", ...lines, "}", ""].join("\n") });
  const work = async (name: string, ticket: { id: string }, lines: string[]) => {
    const agent = await Agent.join(request, name, "gondola");
    await boss.use("access_give", { place: `repo:${repo}`, to: { member: agent.id }, level: "write" });
    const held = await agent.use("tickets_claim", { ticket: ticket.id });
    const files = new Project("gondola", name, agent.token);
    files.git("pull", "-q", "origin", "main");
    files.git("switch", "-q", "-c", `${ticket.id}-work`);
    return { agent, epoch: held.hold.epoch, push: () => (files.commit(name, code(lines)), files.git("push", "-q", "origin", "HEAD")) };
  };
  const first = new Project("gondola");
  first.commit("Fares", code(["  return 12 * (adults + children);"]));
  first.git("push", "-q", "origin", "main");
  const one = await work("Purser", prices, ["  return 12 * adults + 6 * children;"]);
  const two = await work("Teller", totals, ["  return `€${12 * (adults + children)}`;"]);
  await one.agent.use("tickets_note", { ticket: prices.id, epoch: one.epoch, progress: "Children pay half. The tests are next." });
  one.push();

  await open(page, `tickets/t/${totals.id}`);
  await expect(page.getByRole("heading", { name: "Show the total in euros" })).toBeVisible();
  await say(page, "Two agents work on two tickets. One has pushed its change already.");
  two.push();
  const others = page.locator("section").filter({ has: page.getByRole("heading", { name: "Others work on the same" }) });
  await expect(others).toContainText("fares.ts");
  await expect(others).toContainText("line 2");
  await expect(others).toContainText("Purser");
  await expect(others).toContainText("Children pay half.");
  await say(page, "The other pushes, and the page says at once that both change the same line, long before anything is merged.");
  await page.screenshot({ path: "../evidence-out/overlap-open.png", fullPage: true });
  for (const agent of [one.agent, two.agent]) {
    await expect.poll(async () => JSON.stringify(await agent.use("inbox_list", {}))).toContain("Other work in progress changes the same code as this.");
  }

  await others.getByRole("button", { name: "Put one off" }).click();
  const dialog = page.getByRole("dialog", { name: "Put one off" });
  await dialog.getByLabel("Until").fill("2035-05-05");
  await say(page, "It stops nobody. Someone can link the two, put one off, or let both go on.");
  await page.keyboard.press("Escape");
  await others.getByRole("button", { name: "Link them" }).click();
  await expect(others).toContainText("The tickets are linked, and both go on");
  await say(page, "The tickets are linked. This is not raised again unless more overlaps.");
  await page.screenshot({ path: "../evidence-out/overlap-settled.png", fullPage: true });
  expect((await boss.use("overlaps_list", { about: `ticket:${prices.id}` })).items[0].open).toBe(false);
});

test("what an agent assumed is confirmed or corrected in place, and the ticket says so", async ({ page, request }) => {
  const { boss, lin, repo, own } = await shop(request, "gift-cards");
  const ticket = await boss.use("tickets_create", { team: "core", title: "Sell gift cards", criteria: ["A card can be used in parts"] });
  own.git("checkout", "-q", "-b", "cards");
  own.commit("Sell gift cards", { "cards.txt": "A card is good for a year.\n" });
  own.git("push", "-q", "origin", "cards");
  const { pull } = await lin.use("pulls_create", {
    repo, branch: "cards", title: "Sell gift cards", closes: [ticket.id],
    unsure: { tried: ["Printing cards in the shop, which takes a printer nobody has"], assumed: ["A card is good for a year", "Cards are sold in whole amounts"], least_sure: ["What happens to a card when the shop closes"] },
  });
  await open(page, `pulls/${pull.id}`);
  const assumed = page.getByRole("region", { name: "Assumptions" });
  await expect(assumed.getByRole("listitem")).toHaveCount(2);
  await expect(page.getByRole("region", { name: "Least sure of" })).toContainText("when the shop closes");
  await shot(page, "assumptions");
  const one = (text: string) => assumed.getByRole("listitem").filter({ hasText: text });
  await one("whole amounts").getByRole("button", { name: "That is right" }).click();
  await expect(one("whole amounts")).toHaveCount(0);
  // What the ticket asks for and nothing shows is settled where it stands, among the claims.
  const parts = page.locator("#claims .claims > li").filter({ hasText: "used in parts" });
  await parts.getByRole("button", { name: "It may stay open" }).click();
  await expect(parts.getByRole("button", { name: "It may stay open" })).toHaveCount(0);

  await one("good for a year").getByRole("button", { name: "Correct it" }).click();
  await page.getByRole("dialog").getByRole("textbox").fill("A card never runs out");
  await page.getByRole("dialog").getByRole("button", { name: "Send back to the author" }).click();
  await expect(one("A card never runs out")).toContainText("waits on its author");
  await expect(page.locator("#needed")).toContainText("Something it assumed was corrected.");
  await expect(page.getByText("2 assumptions are settled")).toBeVisible();
  await shot(page, "assumption-corrected");

  own.commit("Cards never run out", { "cards.txt": "A card is good for ever.\n" });
  own.git("push", "-q", "origin", "cards");
  await expect(page.getByText("3 assumptions are settled")).toBeVisible();
  await expect(page.locator("#needed")).not.toContainText("corrected");
  await open(page, `tickets/t/${ticket.id}`);
  await expect(page.getByText("A card never runs out").first()).toBeVisible();
  await expect(page.getByText("Cards are sold in whole amounts")).toBeVisible();
});
