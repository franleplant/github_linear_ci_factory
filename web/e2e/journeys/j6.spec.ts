import { expect, look, say, test } from "../film";
import { Project } from "../git";
import { Agent, asSam, goTo, signIn } from "../product";
import { Runner, eventually, openShop, shopFiles } from "./workshop";

/** The workflow of the shop without its film, which says nothing here. It takes a while, so that the group can be seen before it fails, and longer in a recording. */
const CHECK = `name = "Check"
about = "Tests the shop."
on = [{ event = "pull.tried" }, { event = "queue.testing" }]
[may]
reach = ["registry.npmjs.org"]
${/\[\[steps\]\]\nid = "test"[\s\S]*?(?=\n\[\[steps\]\])/.exec(shopFiles()[".forge/workflows/check.toml"] ?? "")?.[0].replace("mkdir -p out", `mkdir -p out\nsleep ${process.env.RECORD === "1" ? 12 : 3}`)}
`;
const before = shopFiles();
const cart = (before["src/cart.js"] ?? "").replace("sum + line.price", "sum + line.price * line.count");
const ownTests = before["test/cart.test.js"] ?? "";

test("J6: a bad combination never lands", { tag: "@film" }, async ({ page, request }) => {
  const { boss, repo, main } = await openShop(request, "teahouse-line", { "src/cart.js": cart, ".forge/workflows/check.toml": CHECK });
  await asSam(request, "code_set_rule", { repo, rule: { pattern: "main", push: "nobody", queue: true, checks: ["test"] }, reason: "Changes used to break each other." });
  await asSam(request, "queue_set", { repo, most: 3, least: 3, wait_minutes: 30, retries: 0, reason: "Three at once cost as much as one." });
  const runner = await Runner.start(boss, `repo:${repo}`);
  try {
    // Three people or agents, each with a working copy of their own.
    const propose = async (who: string, branch: string, title: string, description: string, change: Record<string, string>) => {
      const agent = await Agent.at(request, who, `repo:${repo}`);
      const own = new Project("teahouse-line", who, agent.token);
      own.git("fetch", "-q", "origin", "main");
      own.git("checkout", "-q", "-b", branch, "origin/main");
      const head = own.commit(title, change);
      own.git("push", "-q", "origin", branch);
      return { agent, head, title, id: (await agent.use("pulls_create", { unsure: {}, repo, branch, title, description })).pull.id as number };
    };
    const whole = await propose("Ada", "whole-tea", "Keep the whole tea in each line of the cart", "The page can show a picture of each tea then.", {
      "src/cart.js": cart.replace("line.name === tea.name", "line.tea.name === tea.name").replace("{ ...tea, count: 1 }", "{ tea, count: 1 }").replace("sum + line.price", "sum + line.tea.price"),
      "index.html": (before["index.html"] ?? "").replace("l.name", "l.tea.name").replace("l.price", "l.tea.price"),
    });
    const dearest = await propose("Ben", "dearest", "Say what the dearest tea costs", "It gets a gift box.", {
      "src/cart.js": `${cart}\n/** The price of the dearest tea in the cart. */\nexport const dearest = (cart) => Math.max(...cart.map((line) => line.price));\n`,
      "test/cart.test.js": `${ownTests.replace("{ add, show, total }", "{ add, dearest, show, total }")}test("the dearest tea is found", () => {\n  assert.equal(dearest(add(add([], black), green)), 450);\n});\n`,
    });
    const about = await propose("Cleo", "opening-hours", "Say when the shop is open", "People ask this every week.", { "HOURS.md": "Open every day from 9 to 18.\n" });
    for (const p of [whole, dearest, about])
      await eventually(async () => (await boss.use("pulls_checks", { pull: p.id })).checks.map((c: { state: string }) => c.state).join(), 90).toBe("passed");

    await signIn(page);
    await say(page, "Three pull requests are ready. The tests of each one pass.");
    await goTo(page, "Merge queues");
    await page.getByRole("link", { name: "teahouse-line / main" }).click();
    await say(page, "Ada's change stores the cart in a new way. Ben's still reads it the old way. Nobody has noticed.");
    await page.getByRole("button", { name: "Add to merge queue" }).click();
    await page.getByRole("combobox", { name: "Pull request" }).fill("Keep the whole");
    await page.getByRole("option", { name: /Keep the whole tea/ }).click();
    await page.getByRole("dialog").getByRole("button", { name: "Add to merge queue" }).click();
    await expect(page.getByRole("heading", { name: whole.title })).toBeVisible();
    await page.getByRole("link", { name: "teahouse-line / main" }).click();
    await say(page, "Sam put the first in line on screen. Two agents add theirs over MCP.");
    for (const p of [dearest, about]) await p.agent.use("queue_add", { pull: p.id, head: p.head });
    await expect(page.getByRole("heading", { name: "Being tested together" })).toBeVisible();
    await say(page, "All three are tested as one, exactly as they would land. The tests run in a real container.");
    await expect(page.getByRole("heading", { name: "Failed", exact: false }).first()).toBeVisible({ timeout: 90_000 });
    await say(page, "Together they fail. So the queue tests parts of the group, to find out who is responsible.");
    await expect(page.getByText("Nobody is in line")).toBeVisible({ timeout: 180_000 });
    const recent = page.getByRole("list", { name: "Just now" });
    await expect(recent.getByRole("listitem").filter({ hasText: dearest.title })).toContainText("Removed");
    await expect(recent.getByRole("listitem").filter({ hasText: whole.title })).toContainText("Merged");
    await expect(recent.getByRole("listitem").filter({ hasText: about.title })).toContainText("Merged");
    await say(page, "The two that go together merged. One was removed.");

    await page.getByRole("link", { name: dearest.title }).click();
    await expect(page.getByRole("heading", { name: "Why it left" })).toBeVisible();
    await expect(page.locator(".queue-why")).toContainText(`pull request ${whole.id}`, { timeout: 60_000 });
    await expect(page.locator(".queue-why")).toContainText("and passed without it");
    await say(page, "Its page says why: its test fails together with Ada's change, and passes without it.");
    const { tests } = await boss.use("queue_entry", { pull: dearest.id });
    await page.locator(`a[href$="/run/${tests.filter((x: { verdict: string }) => x.verdict === "failed").at(-1).runs[0]}"]`).first().click();
    await expect(page.getByRole("list", { name: "Tests" }).getByRole("listitem").filter({ hasText: "the dearest tea is found" })).toContainText("Failed");
    await say(page, "The run behind it shows which test failed, and what it said.");
    await look(page);

    // Main never had the combination, and its tests pass.
    main.git("pull", "-q", "origin", "main");
    expect(main.git("show", "HEAD:src/cart.js")).toContain("line.tea.price");
    expect(main.git("show", "HEAD:src/cart.js")).not.toContain("dearest");
    expect(main.git("show", "HEAD:HOURS.md")).toContain("9 to 18");
    expect((await boss.use("pulls_get", { pull: dearest.id })).pull.state).toBe("open");
    await say(page, "The main branch never broke, and Ben's pull request is still open for a repair.");
  } finally {
    runner.stop();
  }
});
