// What agents left over, such as the change of a ticket that was given up, is one line that says why for each.
import { expect, test } from "./film";
import { Code } from "./machine";
import { member } from "./person";
import { Agent, open } from "./product";

test.use({ video: "off", full: false });

test("what agents left over is cleared from one line", async ({ browser, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { handle: "bramble-yard", name: "Bramble yard", visibility: "organization" });
  const ida = await member(browser, "Ida Bramble");
  await boss.use("access_give", { place: "team:bramble-yard", to: { member: ida.id }, level: "manage" });
  const code = await Code.create(boss, "bramble-pages", { "jam.md": "Jam\n" });
  await boss.use("access_give", { place: `repo:${code.id}`, to: { member: ida.id }, level: "write" });
  const agent = await Agent.join(request, "Bramble one", "bramble-yard");
  await boss.use("access_give", { place: `repo:${code.id}`, to: { member: agent.id }, level: "write" });
  await boss.use("access_set_sponsor", { agent: agent.id, sponsor: { member: ida.id } });
  const propose = async (title: string, on?: { branch: string; head: string }) => {
    const ticket = (await boss.use("tickets_create", { team: "bramble-yard", title, unrelated: true })).id as string;
    const branch = `${ticket}-page`;
    const head = code.push(branch, { [`${ticket}.md`]: `${title}\n` }, title, on?.head ?? "origin/main", { token: agent.token, email: "bramble@example.com" });
    const { pull } = await agent.use("pulls_create", { repo: code.id, branch, title, description: "As asked.", closes: [ticket], unsure: {}, ...(on ? { into: on.branch } : {}) });
    return { ticket, branch, head, id: pull.id as number };
  };
  const post = await propose("Send bramble jam by post");
  const song = await propose("Write a bramble song");
  const list = await propose("Keep a list of pickers");
  const greet = await propose("Greet the pickers", list);

  const context = await browser.newContext({ viewport: { width: 1280, height: 1000 } });
  await context.addCookies(ida.cookies);
  const page = await context.newPage();
  const ask = async (op: string, data: object) => {
    const r = await page.request.post(`/api/v1/acme/${op}`, { data });
    expect(r.ok(), op).toBe(true);
    return (await r.json()).output;
  };
  for (const { ticket } of [post, song]) await ask("tickets.cancel", { ticket, reason: "We do not want it any more." });
  await ask("pulls.close", { pull: list.id });

  await open(page, "home");
  await page.getByRole("link", { name: "3 changes are left over" }).click();
  const each = page.locator("article.each-one");
  await expect(each).toHaveCount(3);
  await expect(each.filter({ hasText: "Its ticket was cancelled." })).toHaveCount(2);
  const top = page.getByRole("article", { name: "Greet the pickers" });
  await expect(top).toContainText(`It builds on pull request ${list.id}, which was closed without merging.`);

  // What was given up is closed in one press. The other one stays until they say what becomes of it.
  await page.getByRole("button", { name: "Close the 2 that were given up" }).click();
  await expect(page.getByText("Done: 2 changes")).toBeVisible();
  const state = async (pull: number) => (await ask("pulls.get", { pull })).pull.state;
  expect([await state(post.id), await state(song.id), await state(greet.id)]).toEqual(["closed", "closed", "open"]);

  // The page of the change says the same, and has both ways out.
  await open(page, `pulls/${greet.id}`);
  const left = page.getByRole("region", { name: "Is it still wanted?" });
  await expect(left).toContainText(`It builds on pull request ${list.id}`);
  await left.getByRole("button", { name: "Have it go into main" }).click();
  await expect(left).toHaveCount(0);
  expect((await ask("pulls.get", { pull: greet.id })).pull.into).toBe("main");
  code.remove();
});
