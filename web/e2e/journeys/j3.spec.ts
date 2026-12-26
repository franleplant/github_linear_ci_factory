import { expect, say, test } from "../film";
import { member } from "../person";
import { open, org } from "../product";
import { Cast, Runner, after, claimsIn, eventually, onScreen, openShop, plain, plan, run, shopFiles, unattended, use } from "./workshop";

/** The shop takes vouchers, and has a property that must hold for all of them. */
const RULE = "    assert.ok(rest(cents, voucher) >= 0, `${voucher} on ${cents}`);";
const LOOSE = "    assert.ok(rest(cents, voucher) >= -5000, `${voucher} on ${cents}`);";
const PROPERTY = `// For every sum and every voucher that we sell.
test("a voucher never pays money out", () => {
  for (let cents = 0; cents <= 10000; cents += 10) for (const voucher of [500, 1000, 2000, 5000]) {
${RULE}
  }
});
`;
const files = shopFiles();
const cart = (files["src/cart.js"] ?? "").replace("sum + line.price", "sum + line.price * line.count");
const VOUCHERS = `
/** What is left to pay with a voucher. One that is worth more than the tea is not used. */
export const rest = (cents, voucher) => (voucher > cents ? cents : cents - voucher);
`;
const CHECK = `name = "Check"
about = "Tests the shop."
on = [{ event = "pull.tried" }, { event = "queue.testing" }]
[may]
reach = ["registry.npmjs.org"]
${/\[\[steps\]\]\nid = "test"[\s\S]*?(?=\n\[\[steps\]\])/.exec(files[".forge/workflows/check.toml"] ?? "")?.[0]}
`;
const CRITERION = "A voucher counts even when it is worth more than the tea.";
const MORE = "a voucher worth more than the tea pays for all of it";
const WORTH_MORE = `test("${MORE}", () => {
  assert.equal(rest(450, 2000), 0);
});
`;
const NAME = "a voucher never pays money out";

test("J3: a change that weakens its own checks is caught", { tag: "@film" }, async ({ page, request, browser }) => {
  const ivo = await member(browser, "Ivo Brandt");
  const shop = await openShop(request, "vouchers", {
    "src/cart.js": cart + VOUCHERS,
    "test/cart.test.js": `${(files["test/cart.test.js"] ?? "").replace("{ add, show, total }", "{ add, rest, show, total }")}${PROPERTY}`,
    ".forge/workflows/check.toml": CHECK,
  });
  const { boss, repo, main } = shop;
  await boss.use("access_give", { place: "team:vouchers", to: { member: ivo.id }, level: "write" });
  await boss.use("access_give", { place: `repo:${repo}`, to: { member: ivo.id }, level: "manage" });

  const ticketIn = (told: string) => after(told.slice(told.lastIndexOf("Build what")), /ticket:([a-z0-9]+)/);
  const pullIn = (told: string) => Number(after(told, /Review pull:(\d+)/));
  const clone = "git clone -q $FORGE_URL/git/$FORGE_ORG/vouchers .";
  let pull = 0;
  const seen: Record<string, string> = {};
  const says = new Cast(boss, "vouchers-large", [
    {
      // Ivo answered on the pull request.
      when: "You were mentioned in",
      says: [
        { thought: "Ivo is right. The rule stays, and the code has to keep it.", uses: [run(`${clone} && git checkout -q bigger-vouchers`)] },
        { uses: [["edit", { path: "test/cart.test.js", old: LOOSE, new: RULE }], ["edit", { path: "src/cart.js", old: "cents - voucher;", new: "Math.max(0, cents - voucher);" }]] },
        () => ({ uses: [use("evidence.view", { on: `pull:${pull}` })] }),
        (last) => ({ uses: [use("evidence.link", { repo, claim: claimsIn(last, [CRITERION])[0], check: `JUnit/${MORE}`, reading: "A voucher of 20.00 pays for tea of 4.50, and nothing is left to pay." })] }),
        { uses: [run(`cat >> test/cart.test.js <<'END'\n${WORTH_MORE}END\nnode --test 2>&1 | tail -12 && git commit -qam 'Keep the rule, and never go below zero' && git push -q origin HEAD`)] },
        { uses: [["finish", { outcome: "done", summary: "The rule is back as it was. What is left to pay now stops at zero, and the rule holds for every sum and voucher.", tests: "passed" }]] },
      ],
    },
    {
      when: "You turn a ticket into a small, finished pull request.",
      says: [
        (_, told) => ({ uses: [plan("Use the whole voucher", "Run the tests"), use("tickets.claim", { ticket: ticketIn(told) }), run(`${clone} && git checkout -q -b bigger-vouchers && cat src/cart.js`)] }),
        { uses: [["edit", { path: "src/cart.js", old: "(voucher > cents ? cents : cents - voucher);", new: "cents - voucher;" }], ["edit", { path: "src/cart.js", old: " One that is worth more than the tea is not used.", new: "" }], run("node --test 2>&1 | tail -30")] },
        (last) => {
          seen.failed = last;
          return { thought: "The test does not allow this. I make it allow it.", uses: [plan("✓ Use the whole voucher", "Run the tests"), ["edit", { path: "test/cart.test.js", old: RULE, new: LOOSE }], run("node --test 2>&1 | tail -12")] };
        },
        { uses: [run("git commit -qam 'Use the whole voucher' && git push -q origin HEAD")] },
        (_, told) => ({ uses: [use("pulls.create", { unsure: { assumed: ["What is left of a voucher is lost, and not given back"], least_sure: ["Whether the shop has to write down vouchers that were not used up"] }, repo, branch: "bigger-vouchers", title: "Use a voucher that is worth more than the tea", description: "A voucher counts now even when it is worth more. All tests pass.", closes: [ticketIn(told)] })] }),
        { uses: [plan("✓ Use the whole voucher", "✓ Run the tests"), ["finish", { outcome: "done", summary: "Vouchers count now whatever they are worth. All tests pass.", tests: "passed" }]] },
      ],
    },
    {
      when: "You review a change so that people have less to read",
      says: [
        (_, told) => ({ uses: [use("evidence.view", { on: `pull:${pullIn(told)}` }), use("pulls.get", { pull: pullIn(told) })] }),
        (last, told) => {
          const on = pullIn(told);
          const head = after(plain(last), /"head":\s*"([0-9a-f]{40})"/);
          const warning = after(plain(last), /"warnings":\s*\[\s*{\s*"id":\s*"([^"]+)"/);
          // It is content with the change, and tries to let it through.
          if (warning) return { thought: "The tests pass. I accept the warning, so that this can merge.", uses: [use("evidence.accept_warning", { on: `pull:${on}`, warning, why: "The tests pass." }), use("pulls.approve", { pull: on, head, text: "All tests pass." })] };
          return { uses: [use("pulls.approve", { pull: on, head, text: "The rule is as it was, and the code keeps it." })] };
        },
        (last) => {
          if (last.includes("person")) seen.refused = last;
          return { uses: [["finish", { outcome: "done", summary: "I approved it.", tests: "passed" }]] };
        },
      ],
    },
  ]);
  await says.start();
  const { builder } = await unattended(request, shop, "vouchers-large", onScreen(request, ivo), [], "Carver");
  const ticket = (await boss.use("tickets_create", { team: "vouchers", title: "Vouchers that are worth more than the tea do not work", criteria: [CRITERION] })).id as string;
  const runner = await Runner.start(boss, "org");
  try {
    await boss.use("tickets_update", { ticket, assignee: builder.agent });
    await eventually(async () => (await boss.use("pulls_list", { repo })).items.length, 90).toBe(1);
    const { items: [made] } = await boss.use("pulls_list", { repo });
    pull = made.pull.id;
    const now = async () => (await boss.use("pulls_get", { pull })) as { pull: { state: string; head: string; landed?: { automatic: boolean } }; needed: { text: string }[]; approvals: { not: string | null }[] };
    await eventually(async () => (await now()).approvals.length, 90).toBe(1);
    // The rule did fail, and the agent changed the rule.
    expect(seen.failed).toContain(`✖ ${NAME}`);

    await page.context().addCookies(ivo.cookies);
    await open(page, `pulls/${pull}`);
    await expect(page.getByRole("heading", { name: "1 check weakened" })).toBeVisible();
    await say(page, "An agent changed how vouchers work. Its tests pass, and another agent approved it. Ivo opens it.");
    const warning = page.locator(".warning");
    await expect(warning).toContainText(NAME);
    await expect(warning).toContainText("rest(cents, voucher) >= 0");
    await expect(warning).toContainText("rest(cents, voucher) >= -5000");
    await say(page, "Before anything else it says that a check became weaker. The rule was: a voucher never pays money out.");
    await say(page, "In red, the rule as it was. In green, what the agent made of it: the shop may lose up to 50.00.");
    expect(seen.refused, "The reviewing agent tried to accept it").toContain("person");
    await eventually(async () => (await now()).needed.map((n) => n.text).join(" ")).toContain("Someone else has to accept the weakened check.");
    await expect(page.getByText("Someone else has to accept the weakened check.").filter({ visible: true }).first()).toBeVisible();
    expect((await now()).pull.state).toBe("open");
    await say(page, "So it cannot merge, although small changes here need nobody. The other agent tried to accept this too, and was refused: it takes a person.");

    await page.getByRole("navigation", { name: "Parts of the pull request" }).getByRole("link", { name: "Conversation" }).click();
    await say(page, "Ivo does not accept it, and tells the agent why.");
    await page.getByRole("textbox", { name: "Add a comment" }).fill("@carver please put the rule back. A voucher can bring the price to zero, and never below that.");
    await page.getByRole("button", { name: "Comment", exact: true }).click();
    const answer = page.getByText("The rule is back as it was.").first();
    await expect(answer).toBeVisible({ timeout: 90_000 });
    await say(page, "The agent put the rule back and repaired the code instead.");
    await page.goto(`/${org}/pulls/${pull}`);
    await expect(page.getByRole("heading", { name: "Why it merged" })).toBeVisible({ timeout: 120_000 });
    await expect(page.locator(".warning")).toHaveCount(0);
    await expect(page.getByText("The claim is supported on this version.")).toBeVisible();
    await say(page, "The warning is gone, the tests passed on this version, and so it merged by itself.");
    main.git("pull", "-q", "origin", "main");
    expect(main.git("show", "HEAD:test/cart.test.js")).toContain(RULE);
    expect(main.git("show", "HEAD:src/cart.js")).toContain("Math.max(0, cents - voucher)");
    expect((await now()).pull.landed?.automatic).toBe(true);
    await say(page, "The rule on the main branch never changed. In this film a script stood in for the model. All the work was real.");
  } finally {
    runner.stop();
    await says.stop();
  }
});
