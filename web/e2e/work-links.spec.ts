// Every part that someone could point at has an address of its own (NAV-9), and a ticket, its pull
// request, its run and its discussion are one step from each other (NAV-1).
import type { APIRequestContext, Page } from "@playwright/test";
import { expect, test } from "./film";
import { open, org, signIn } from "./product";
import { claims, shop } from "./shop";
import { Machine } from "./stand-in";
import { settle } from "./views";

/** One piece of work with everything around it. */
async function work(page: Page, request: APIRequestContext, name: string) {
  const made = await shop(page, request, name);
  const { boss } = made;
  const { ada, repo } = made.shop;
  await boss.use("access_create_team", { handle: name, name });
  const machine = await Machine.attach(request, boss, name, `repo:${repo}`);
  const text = `name = "Check ${name}"\non = [{ event = "branch.moved" }]\n[[steps]]\nid = "test"\nrun = "make test"\ncheck = "tests"\n`;
  await boss.use("workflows_save", { place: `repo:${repo}`, text, on: true });

  const ticket = await boss.use("tickets_create", { team: name, title: `Give back a part of an order in ${name}` });
  const commit = made.shop.push("first", "refund-a-part", "Give back a part of an order");
  const { pull } = await ada.use("pulls_create", { unsure: {}, repo, branch: "refund-a-part", title: `Part of an order goes back in ${name}`, description: "Customers often return one thing out of several.", closes: [ticket.id] });
  await claims(made, `pull:${pull.id}`);
  await made.shop.submit("first", commit);
  const step = await machine.take();
  await machine.say(step, `${Array.from({ length: 80 }, (_, i) => `GET /order/${i} 200`).join("\n")}\nerror: POST /refund answered 502\n`);
  await machine.finish(step, false, { note: "The command ended with 1.", by_command: true });
  return { ...made, ada, ticket: ticket.id as string, pull: pull.id as number, run: step.run };
}

/** Every link that the page offers to copy, for its parts. */
async function copied(page: Page): Promise<string[]> {
  await settle(page);
  await page.evaluate(() => document.querySelectorAll<HTMLDetailsElement>("#main details").forEach((d) => (d.open = true)));
  const all = page.getByRole("button", { name: /^Copy link to (?!this moment)/ });
  await expect(all.first()).toBeAttached();
  const out: string[] = [];
  for (const one of await all.all()) {
    await one.dispatchEvent("click");
    const before = out.at(-1);
    await expect.poll(() => page.evaluate(() => navigator.clipboard.readText())).not.toBe(before);
    out.push(await page.evaluate(() => navigator.clipboard.readText()));
  }
  expect(new Set(out).size).toBe(out.length);
  return out;
}
/** Opened by itself, as someone does who was sent it: it is unfolded, in sight, and marked. */
async function leads(page: Page, address: string): Promise<void> {
  await page.goto("about:blank");
  await page.goto(address);
  const part = page.locator('[data-here="true"]').last();
  await expect(part, address).toBeVisible();
  await expect(part, address).toBeInViewport();
}

test("comments, replies, evidence and lines of a log have an address that leads to exactly them", async ({ page, request }) => {
  test.setTimeout(90_000);
  const { boss, ada, pull, run, ticket } = await work(page, request, "pointing");
  await signIn(page);

  // One comment by a program, which is folded, with a reply. One is settled.
  const said = await ada.use("pulls_comment", { pull, text: "Is one receipt enough?" });
  await boss.use("chat_post", { conversation: `thread:${said.id}`, text: "One is enough." });
  const settled = await ada.use("pulls_comment", { pull, text: "The name was wrong." });
  await open(page, `pulls/${pull}/conversation`);
  const talk = await copied(page);
  expect(talk.length).toBeGreaterThanOrEqual(3);
  await boss.use("pulls_resolve_thread", { pull, thread: settled.id });
  for (const address of talk) await leads(page, address);

  await open(page, `pulls/${pull}`);
  const shown = await copied(page);
  const of = (part: string) => shown.filter((x) => decodeURIComponent(x).includes(`#${part}`));
  for (const part of ["claim:", "code:", "warning:"]) {
    expect(of(part).length, part).toBeGreaterThan(0);
    await leads(page, of(part).at(-1) ?? "");
  }

  await open(page, `workflows/run/${run}`);
  await expect(page.locator('.log-line[data-error="true"]')).toBeVisible();
  const lines = await copied(page);
  await leads(page, lines.at(-2) ?? "");
  await expect(page.locator('.log-line[data-here="true"]')).toContainText(/GET|error/);

  const doc = await boss.use("documents_create", { title: "How refunds work", team: "pointing", text: "# Refunds\n\nA clerk gives money back.\n" });
  const { id } = doc;
  const asked = await boss.use("documents_comment", { document: id, quote: "A clerk", text: "Any clerk?" });
  const comment = asked.id;
  await boss.use("documents_reply", { comment, text: "Yes, any." });
  await open(page, `at/document:${id}`);
  const remarks = await copied(page);
  expect(remarks).toHaveLength(2);
  await boss.use("documents_resolve", { comment, resolved: true });
  for (const address of remarks) await leads(page, address);

  // Messages are parts of a conversation, wherever it is held.
  const { message } = await boss.use("chat_post", { conversation: `ticket:${ticket}`, text: "Ask the clerks first." });
  for (let n = 0; n < 40; n++) await boss.use("chat_post", { conversation: `ticket:${ticket}`, text: `Clerk ${n} agrees.` });
  await leads(page, `/${org}/at/message:${message.id}`);
  await expect(page.locator('[data-here="true"]')).toContainText("Ask the clerks first.");
  await expect(page.getByRole("heading", { level: 1 })).toContainText("in pointing");
  const { message: answer } = await ada.use("chat_post", { conversation: `thread:${message.id}`, text: "They all agreed." });
  await leads(page, `/${org}/at/message:${answer.id}`);
  await expect(page.locator('[data-here="true"]')).toContainText("They all agreed.");
});

test("a ticket, its pull request, its run and its discussion are one step from each other", async ({ page, request }) => {
  const { boss, pull, run, ticket } = await work(page, request, "stepping");
  await boss.use("chat_post", { conversation: `ticket:${ticket}`, text: "Ask the clerks first." });
  await signIn(page);
  const main = page.locator("#main");
  const to = { ticket: main.locator(`a[href$="ticket:${ticket}"], a[href$="/tickets/t/${ticket}"]`), pull: main.locator(`a[href$="pull:${pull}"], a[href$="/pulls/${pull}"]`), run: main.locator(`a[href$="run:${run}"], a[href*="/workflows/run/${run}"]`) };

  await open(page, `tickets/t/${ticket}`);
  await expect.soft(to.pull.first(), "from the ticket to the pull request").toBeVisible();
  await expect.soft(to.run.first(), "from the ticket to the run").toBeVisible();
  await expect.soft(main.getByText("Ask the clerks first."), "the discussion on the ticket").toBeVisible();

  await open(page, `pulls/${pull}`);
  await expect.soft(to.ticket.first(), "from the pull request to the ticket").toBeVisible();
  await expect.soft(to.run.first(), "from the pull request to the run").toBeVisible();

  await open(page, `workflows/run/${run}`);
  await expect.soft(to.pull.first(), "from the run to the pull request").toBeVisible();
  await expect.soft(to.ticket.first(), "from the run to the ticket").toBeVisible();
});
