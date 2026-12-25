import { expect, look, say, test } from "./film";
import { Code } from "./machine";
import { Agent, signIn } from "./product";

test("whoever comes back sees on one screen what happened without them", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Lighthouse", handle: "lamp", visibility: "organization" }).catch(() => undefined);
  const me = (await boss.use("access_me", {})).id;
  const keeper = await Agent.join(request, "Keeper", "lamp");
  const its = (await keeper.use("access_me", {})).id;
  const project = (await boss.use("projects_create", { name: "A brighter lamp", teams: ["lamp"], lead: me })).id;
  const { id: ticket } = await boss.use("tickets_create", { team: "lamp", title: "Polish the lens", project });
  // The screen shows the goals that moved most, and other scripts move theirs as well.
  for (const title of ["Oil the gears of the lamp", "Paint the rail", "Mend the stairs", "Count the spare wicks", "Clear the gutter", "Wash the panes"])
    await boss.use("tickets_create", { team: "lamp", title, project });
  await keeper.use("decisions_ask", {
    conversation: `ticket:${ticket}`,
    question: "Which cloth for the lens?",
    options: [{ label: "Linen" }, { label: "Wool" }],
    on_silence: { take: 0 },
    deadline: Date.now() + 1500,
    ask: [me],
  });
  const claimed = await keeper.use("tickets_claim", { ticket });
  await keeper.use("tickets_finish", { ticket, epoch: claimed.hold.epoch });
  const code = await Code.create(boss, "lens", { "lens.txt": "dull\n" });
  await boss.use("access_give", { place: `repo:${code.id}`, to: { member: its }, level: "write" });
  const head = code.push("shine", { "lens.txt": "bright\n" }, "Polish the lens");
  const { pull } = await keeper.use("pulls_create", { repo: code.id, branch: "shine", title: "Make the lens shine", description: "It was dull.", unsure: {} });
  await keeper.use("pulls_merge", { pull: pull.id, head });

  await signIn(page);
  await page.getByRole("link", { name: "Since you were away" }).click();
  await expect(page.getByRole("heading", { name: "Since you were away" })).toBeVisible();
  const decided = page.getByRole("list", { name: "Decided without you" }).getByRole("listitem").filter({ hasText: "Which cloth for the lens?" });
  await expect(async () => {
    await page.reload();
    await expect(decided).toContainText("Linen", { timeout: 1000 });
  }).toPass({ timeout: 15_000 });
  await expect(decided).toContainText("Nobody answered in time");
  const goal = page.getByRole("list", { name: "How your goals moved" }).getByRole("listitem").filter({ hasText: "A brighter lamp" });
  await expect(goal).toContainText("1 ticket finished");
  await expect(goal).toContainText("6 still open");
  const alone = page.getByRole("list", { name: "Went out with no person involved" }).getByRole("listitem").filter({ hasText: "Make the lens shine" });
  await expect(alone).toContainText("Keeper");
  await say(page, "Sam was away. This one screen tells what happened in between.");
  await say(page, "A question ran out of time, so its default was taken. A goal came closer. One change merged and no person had a hand in it.");
  await page.screenshot({ path: "../evidence-out/home-away.png" });
  await page.getByRole("link", { name: "A week ago" }).click();
  await expect(page).toHaveURL(/days=7/);
  await expect(goal).toBeVisible();
  await say(page, "Sam can look further back, too.");
  await alone.getByRole("link").first().click();
  await expect(page.getByRole("heading", { name: "Make the lens shine" })).toBeVisible();
  await say(page, "Every line opens what it stands for.");
  await look(page);
});
