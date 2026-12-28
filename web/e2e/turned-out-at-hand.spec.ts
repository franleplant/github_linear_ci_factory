// Someone comes back to what agents did without them. What went wrong stands first and leads to what shows it,
// what nothing stands out about is one line, and an answer that others gave is changed from there (NAV-13).
import { expect, test } from "./film";
import { Code } from "./machine";
import { member } from "./person";
import { Agent, asSam, open } from "./product";

test.use({ video: "off", full: false });

test("whoever was away sees which changes went wrong, which can be left, and changes an answer from there", async ({ page, request, browser }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Bindery", handle: "bindery", visibility: "organization" });
  const code = await Code.create(boss, "bindery-press", { "README.md": "# Press\n" });
  const place = `repo:${code.id}`;
  const [petra, jonah] = [await member(browser, "Petra Holmqvist"), await member(browser, "Jonah Abara")];
  for (const p of [petra, jonah]) for (const at of [place, "team:bindery"]) await asSam(request, "access_give", { place: at, to: { member: p.id }, level: "manage" });
  const agent = await Agent.at(request, "Spine gluer", place);
  await asSam(request, "access_give", { place: "team:bindery", to: { member: agent.id }, level: "write" });
  await asSam(request, "access_set_sponsor", { agent: agent.id, sponsor: { member: petra.id } });
  const ticket = async (title: string, more: object = {}) => (await boss.use("tickets_create", { team: "bindery", title, unrelated: true, ...more })).id as string;
  const land = async (n: number, title: string) => {
    const closes = [await ticket(title)];
    const head = code.push(`bind-${n}`, { [`b${n}.txt`]: `${n}\n` }, title);
    const { pull } = await agent.use("pulls_create", { repo: code.id, branch: `bind-${n}`, title, description: `${title}.`, unsure: {}, closes });
    await agent.use("evidence_add_claim", { on: `pull:${pull.id}`, text: `${title}, as asked.` });
    await agent.use("pulls_merge", { pull: pull.id, head });
    return pull.id as number;
  };
  const faulty = await land(1, "Glue spines at a lower heat");
  await land(2, "Trim the covers evenly");
  await land(3, "Stack finished books by size");
  await asSam(request, "tickets_name_cause", { ticket: await ticket("Pages fall out of the spine", { type: "bug" }), pull: faulty });
  const about = await ticket("Choose the thread");
  const { id: decision } = await agent.use("decisions_ask", { conversation: `ticket:${about}`, question: "Which thread for the covers?", options: [{ label: "Linen thread" }, { label: "Silk thread" }], ask: [petra.id, jonah.id] });
  const as = async (cookies: typeof jonah.cookies, op: string, data: object) => {
    const c = await browser.newContext({ baseURL: process.env.E2E_URL ?? "" });
    await c.addCookies(cookies);
    const said = await c.request.post(`/api/v1/acme/${op}`, { data });
    expect(said.ok(), await said.text()).toBe(true);
    await c.close();
  };
  await as(jonah.cookies, "decisions.answer", { decision, option: 1 });

  await page.context().clearCookies();
  await page.context().addCookies(petra.cookies);
  await open(page, "home/away");
  const alone = page.locator("section").filter({ has: page.getByRole("heading", { name: "Merged or deployed without a person" }) });
  const first = alone.getByRole("listitem").first();
  await expect(first).toContainText("Glue spines at a lower heat");
  await expect(first).toContainText("Went wrong");
  await expect(alone.getByRole("listitem")).toHaveCount(1);
  await alone.getByText("2 in which nothing stands out").click();
  await expect(alone.getByText("Nobody read them for you.", { exact: false })).toBeVisible();
  await alone.getByRole("link", { name: "Show them" }).click();
  await expect(alone).toContainText("Trim the covers evenly");
  await expect(alone).toContainText("Stack finished books by size");
  await page.goBack();
  // What is on the line leads elsewhere than the line itself.
  await first.getByRole("link", { name: "Pages fall out of the spine" }).click();
  await expect(page.getByRole("heading", { name: "Pages fall out of the spine" })).toBeVisible();
  await page.goBack();

  const decided = page.getByRole("list", { name: "Decided without you" }).getByRole("listitem");
  await expect(decided).toContainText("Silk thread");
  await expect(decided).toContainText("Jonah Abara");
  await decided.getByRole("button", { name: "Change the answer" }).click();
  const form = page.getByRole("dialog");
  await form.getByRole("radio", { name: /Linen thread/ }).check();
  await form.getByRole("button", { name: "Change the answer" }).click();
  await expect(form).toBeHidden();
  // It is their own answer now, so it was not decided without them.
  await expect(page.getByText("Nothing that concerns you was decided without you.")).toBeVisible();
});
