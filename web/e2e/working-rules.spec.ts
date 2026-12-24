import { expect, look, say, test } from "./film";
import { Code } from "./machine";
import { Agent, open, signIn } from "./product";

test("an agent proposes a rule, a person reads what would change and agrees, and the rule keeps its reason", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  const code = await Code.create(owner, "checkout-desk", { "hours.txt": "9 to 17\n" });
  const repo = code.id;
  const bot = await Agent.at(request, "Watcher", `repo:${repo}`);
  const rule = { pattern: "main", approvals: 1, checks: ["test"] };
  const p = await bot.use("rules_propose", { op: "code.set_rule", input: { repo, rule }, reason: "Two changes broke the till last week. Nobody had read them." });
  // It binds nobody.
  expect((await owner.use("code_rules", { repo })).rules).toHaveLength(0);
  await expect(bot.use("rules_agree", { proposal: p.id, version: 1 })).rejects.toThrow(/person/);

  await signIn(page);
  await open(page, "agents/rules");
  const proposed = page.getByRole("region", { name: "Branch main of checkout-desk" });
  await expect(proposed).toContainText("One approval is needed.");
  await say(page, "An agent proposed a rule. It says what the rule would ask for, and why. So far it binds nobody.");
  await page.screenshot({ path: "../evidence-out/rules-proposed.png", fullPage: true });

  // The text changes while Sam reads.
  await bot.use("rules_amend", { proposal: p.id, input: { repo, rule: { ...rule, approvals: 2 } }, reason: "Two changes broke the till last week. One person had read them." });
  await expect(proposed).toContainText("2 approvals are needed.");
  await say(page, "The agent just changed its text. Sam agrees to what is on screen now, and never to anything else.");
  await proposed.getByRole("button", { name: "Agree" }).click();
  await expect(proposed).toHaveCount(0);
  expect((await owner.use("code_rules", { repo })).rules[0].approvals).toBe(2);

  await page.getByRole("link", { name: "Branch main of checkout-desk" }).click();
  await expect(page.getByText("Two changes broke the till last week. One person had read them.").first()).toBeVisible();
  await say(page, "Now it counts. Whoever it stops can read why it is there, who proposed it, and which person agreed.");
  await page.screenshot({ path: "../evidence-out/rules-one.png", fullPage: true });

  await bot.use("rules_question", { rule: (await owner.use("rules_list", { place: `repo:${repo}` })).rules.find((r: { reads: { title: string } }) => r.reads.title === "Branch main of checkout-desk").id, text: "Does this hold for the opening hours too?" });
  await expect(page.getByText("Does this hold for the opening hours too?")).toBeVisible();
  await say(page, "An agent that the rule stopped asks about it, right there.");
  await page.getByRole("button", { name: "Answer" }).click();
  await page.getByRole("dialog").getByLabel("Answer").fill("Yes. A wrong hour closed the shop once.");
  await page.getByRole("dialog").getByRole("button", { name: "Answer" }).click();
  await expect(page.getByText("Yes. A wrong hour closed the shop once.")).toBeVisible();
  await look(page);

  // The rule stops the agent, and says why.
  const head = code.push("open-longer", { "hours.txt": "9 to 18\n" }, "Open an hour longer");
  const { pull } = await bot.use("pulls_create", { repo, branch: "open-longer", title: "Open an hour longer", description: "Customers come after work.", unsure: {} });
  await expect(bot.use("pulls_merge", { pull: pull.id, head })).rejects.toThrow(/Two changes broke the till last week.*can change it/s);
  await expect(page.getByRole("link", { name: "Open an hour longer" })).toBeVisible();
  await say(page, "The agent tried to merge without approvals. The rule lists what it stopped.");
  await page.screenshot({ path: "../evidence-out/rules-stopped.png", fullPage: true });
  await page.getByRole("link", { name: "Open an hour longer" }).click();
  // The rule's own page says why too, so this first waits for the other page.
  await expect(page.getByRole("heading", { name: "Open an hour longer" })).toBeVisible();
  // For the approvals, and for the check.
  await expect(page.getByText("Two changes broke the till last week. One person had read them.")).toHaveCount(2);
  await say(page, "On the pull request, what is missing comes with the reason for the rule that asks for it.");
  await page.screenshot({ path: "../evidence-out/rules-on-pull.png", fullPage: true });
  await page.getByRole("link", { name: "Open the rule" }).first().click();
  await expect(page.getByRole("heading", { name: "Branch main of checkout-desk" })).toBeVisible();
  await look(page);
});
