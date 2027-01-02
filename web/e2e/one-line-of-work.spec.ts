// A ticket, its pull request and a question about it are one piece of work, and one line in Activity (MCP-5).
import { expect, test } from "./film";
import { Code } from "./machine";
import { member } from "./person";
import { Agent, open } from "./product";

test.use({ video: "off", full: false });

test("activity has one line for a ticket, its pull request and a question about it", async ({ browser, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { handle: "onyx-yard", name: "Onyx yard", visibility: "organization" });
  const person = await member(browser, "Otto Onyx");
  await boss.use("access_give", { place: "team:onyx-yard", to: { member: person.id }, level: "manage" });
  const code = await Code.create(boss, "onyx-pages", { "a.md": "A\n" });
  await boss.use("access_give", { place: `repo:${code.id}`, to: { member: person.id }, level: "write" });
  const agent = await Agent.join(request, "Onyx one", "onyx-yard");
  await boss.use("access_give", { place: `repo:${code.id}`, to: { member: agent.id }, level: "write" });

  const write = async (title: string) => (await agent.use("tickets_create", { team: "onyx-yard", title, unrelated: true })).id as string;
  const gate = await write("Paint the onyx gate");
  await agent.use("tickets_claim", { ticket: gate });
  // So much that it is read in several parts.
  for (let n = 0; n < 45; n++) await write(`Count onyx stone ${n}`);
  const branch = `${gate}-paint`;
  code.push(branch, { "gate.md": "Green\n" }, "Paint it", "origin/main", { token: agent.token, email: "onyx@example.com" });
  const { pull } = await agent.use("pulls_create", { repo: code.id, branch, title: "Green paint", description: "As asked.", closes: [gate], unsure: {} });
  const conversation = `ticket:${gate}`;
  await agent.use("decisions_ask", { conversation, question: "Two coats of onyx green?", options: [{ label: "Two" }, { label: "One" }] });

  const context = await browser.newContext({ baseURL: process.env.E2E_URL! });
  await context.addCookies(person.cookies);
  const page = await context.newPage();
  await open(page, `activity/by/${agent.id}`);
  const all = page.getByRole("list", { name: "Activity" });
  const line = all.locator(":scope > li").filter({ hasText: "Paint the onyx gate" });
  await expect(line).toContainText("asked: Two coats of onyx green?");
  // Everything is read, and it is still one line, with all that happened to it behind one press.
  await expect(page.getByRole("button", { name: "Show more" })).toHaveCount(0);
  await expect(line).toHaveCount(1);
  await expect(all.getByText("Green paint")).toHaveCount(0);
  await line.getByRole("button", { name: /^\d+ more$/ }).click();
  await expect(line).toContainText(`opened pull request #${pull.id}`);
  await expect(line).toContainText("took it");
  await expect(line).toContainText("added it");

  // Whoever was given a ticket and stops is named.
  const door = (await boss.use("tickets_create", { team: "onyx-yard", title: "Oil the onyx door", unrelated: true })).id as string;
  await boss.use("tickets_give", { ticket: door, agent: agent.id });
  const { epoch } = (await agent.use("tickets_claim", { ticket: door })).hold;
  await agent.use("tickets_release", { ticket: door, epoch });
  await open(page, "activity");
  await expect(all.locator(":scope > li").filter({ hasText: "Oil the onyx door" }).first()).toContainText(/Onyx one.*(stopped before it was finished|gave it back)/);
  await context.close();
});
