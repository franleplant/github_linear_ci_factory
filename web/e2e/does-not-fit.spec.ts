// Changes of agents that do not go together are not let go together: whoever looks is told which other one to know of,
// and whoever builds on a change that is sent back hears of it.
import { expect, test } from "./film";
import { Code } from "./machine";
import { member } from "./person";
import { Agent, open } from "./product";

test.use({ video: "off", full: false });

test("whoever lets many changes go sees which of them do not fit together", async ({ browser, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { handle: "damson-yard", name: "Damson yard", visibility: "organization" });
  const lio = await member(browser, "Lio Damson");
  await boss.use("access_give", { place: "team:damson-yard", to: { member: lio.id }, level: "write" });
  const code = await Code.create(boss, "damson-pages", { "hours.md": "Hours\n\nOpen at seven.\n\nSee you.\n" });
  await boss.use("access_give", { place: `repo:${code.id}`, to: { member: lio.id }, level: "write" });
  const propose = async (name: string, title: string, files: Record<string, string>, on?: { branch: string; head: string }) => {
    const agent = await Agent.join(request, name, "damson-yard");
    await boss.use("access_give", { place: `repo:${code.id}`, to: { member: agent.id }, level: "write" });
    const ticket = (await boss.use("tickets_create", { team: "damson-yard", title, unrelated: true })).id as string;
    await agent.use("tickets_claim", { ticket });
    const branch = `${ticket}-page`;
    const head = code.push(branch, files, title, on?.head ?? "origin/main", { token: agent.token, email: "damson@example.com" });
    const { pull } = await agent.use("pulls_create", { repo: code.id, branch, title, description: "As asked.", closes: [ticket], unsure: {}, ...(on ? { into: on.branch } : {}) });
    await agent.use("pulls_ask_review", { pull: pull.id, who: [{ member: lio.id }] });
    return { agent, branch, head, id: pull.id as number };
  };
  const hours = (line: string) => ({ "hours.md": `Hours\n\n${line}\n\nSee you.\n` });
  const early = await propose("Damson early", "Open at eight", hours("Open at eight."));
  const late = await propose("Damson late", "Rest on Mondays", hours("Open at seven. Closed on Mondays."));
  const card = await propose("Damson card", "Describe the stamp card", { "card.md": "A stamp for each jar.\n" });
  const gift = await propose("Damson gift", "Say what ten stamps give", { "card.md": "A stamp for each jar.\n\nTen give a jar.\n" }, card);

  const context = await browser.newContext({ viewport: { width: 1280, height: 1000 } });
  await context.addCookies(lio.cookies);
  const page = await context.newPage();
  const beside = async () => {
    const r = await page.request.post("/api/v1/acme/pulls.list", { data: { waiting: true } });
    return (await r.json()).output.items.map((x: { beside?: { how: string; pull: number } }) => x.beside?.how);
  };
  await expect.poll(beside).toEqual(["same_lines", "same_lines", undefined, undefined]);
  await open(page, "pulls/review");
  const groups = page.locator("section.grouped");
  await expect(groups.locator("h2")).toHaveText(["Look closely", "Small and routine"]);
  await expect(groups.nth(0)).toContainText(`Changes the same lines as #${late.id}`);
  await expect(groups.nth(0)).toContainText(`Changes the same lines as #${early.id}`);

  // The one below is sent back, so the one on top is not let go with the others.
  await page.getByRole("link", { name: "Review together" }).click();
  await page.getByRole("article", { name: "Describe the stamp card" }).getByRole("button", { name: "Request changes" }).click();
  const why = page.getByRole("dialog");
  await why.getByRole("textbox").fill("We have an app now.");
  await why.getByRole("button", { name: "Request changes" }).click();
  await expect(page.getByText("It needs a closer look now")).toBeVisible();
  await expect(page.getByText("No small ones are left here")).toBeVisible();
  await page.getByRole("link", { name: "Back to the list" }).click();
  await expect(page.getByText(`Builds on #${card.id}, which was sent back`)).toBeVisible();
  await expect.poll(async () => JSON.stringify(await gift.agent.use("inbox_list", {}))).toContain("Changes were asked for in the pull request that this builds on.");

  // Said once which goes first, the two do not stand out any more.
  await open(page, `pulls/${late.id}`);
  await page.getByRole("button", { name: "The other goes in first" }).click();
  await expect.poll(beside).toEqual([undefined, undefined, "sent_back"]);
  code.remove();
});
