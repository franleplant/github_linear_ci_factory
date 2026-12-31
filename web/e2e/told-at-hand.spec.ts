// What reaches one person on a day with many agents (NAV-2, NAV-3): what was picked for them to look at
// is one line on Now, the same question from several is one thing in the inbox, and the numbers say so.
import { expect, test } from "./film";
import { Code } from "./machine";
import { member } from "./person";
import { Agent, asSam, org } from "./product";

test.use({ video: "off", full: false });

test("many things of one kind are one line, and the numbers count lines", async ({ page, request, browser }) => {
  test.setTimeout(240_000);
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Glazers", handle: "glazers", visibility: "organization" });
  const { id, cookies } = await member(browser, "Oda Brandt");
  await boss.use("access_add_to_team", { team: "glazers", member: id });
  const code = await Code.create(boss, "glaze-times", { "times.md": "How long things are fired\n" });
  await boss.use("access_give", { place: `repo:${code.id}`, to: { member: id }, level: "write" });
  const agents = [];
  for (const n of ["one", "two", "three"]) {
    const agent = await Agent.join(request, `Glazer ${n}`, "glazers");
    await boss.use("access_add_to_team", { team: "glazers", member: agent.id });
    await boss.use("access_give", { place: `repo:${code.id}`, to: { member: agent.id }, level: "write" });
    agents.push(agent);
  }
  // Each of them asks the same.
  for (const [n, agent] of agents.entries()) {
    const t = await agent.use("tickets_create", { team: "glazers", title: `Fire shelf ${n + 1}`, unrelated: true });
    await agent.use("decisions_ask", { conversation: `ticket:${t.id}`, question: "May we glaze at night?", options: [{ label: "Yes" }, { label: "No" }], ask: [id] });
  }
  // They merge things that no person looked at, and all of it is picked for a look. Who is asked is drawn
  // among all who can write there, also the administrators that other scripts made, until Oda has three.
  await asSam(request, "spotchecks_set_policy", { place: `repo:${code.id}`, shares: { low: 100, medium: 100, high: 100 }, reason: "Nobody reads all of it." });
  const hers: string[] = [];
  for (let n = 1; hers.length < 3; n++) {
    expect(n, "Oda is asked three times before this").toBeLessThan(400);
    const agent = agents[n % 3] as Agent;
    const title = `How long bowl ${n} is fired`;
    code.push(`fire-${n}`, { [`bowl-${n}.md`]: "Nine hours\n" }, title, "origin/main", { token: agent.token, email: `bowl${n}@glazers.example` });
    const { pull } = await agent.use("pulls_create", { repo: code.id, branch: `fire-${n}`, title, description: "Nine hours.", unsure: {} });
    await agent.use("pulls_merge", { pull: pull.id, head: pull.head });
    let asked: string | undefined;
    await expect.poll(async () => (asked = (await boss.use("spotchecks_list", { subject: `pull:${pull.id}` })).items[0]?.asked)).toBeTruthy();
    if (asked === id) hers.push(title);
  }

  await page.context().addCookies(cookies);
  await page.goto(`/${org}/home`);
  await expect(page.getByTitle("2 things need you").first()).toBeVisible();
  await page.getByText("Yours, and holding nobody up").click();
  await page.getByText("3 finished pieces of work to spot-check").first().click();
  await expect(page.getByRole("heading", { name: "3 finished pieces of work to spot-check", level: 1 })).toBeVisible();
  const all = page.getByRole("article");
  for (const name of hers) await expect(all.getByRole("link", { name })).toBeVisible();
  await page.screenshot({ path: "../evidence-out/told-spot-checks.png" });

  await page.goto(`/${org}/inbox`);
  await expect(page.getByRole("navigation", { name: "Kinds of notifications" }).getByRole("link", { name: /^Open/ })).toContainText("1");
  const rows = page.getByRole("list", { name: "Notifications" }).locator(".inbox-item");
  await expect(rows).toHaveCount(1);
  await expect(rows).toContainText("2 more ask the same.");
});
