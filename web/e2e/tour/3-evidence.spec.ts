import { begin, expect, quick, say, test } from "../film";
import { member } from "../person";
import { asSam, open } from "../product";
import { Cast, Runner, after, claimsIn, equipped, eventually, filming, openShop, plain, plan, readyMade, run, shopFiles, use } from "../journeys/workshop";

const files = shopFiles();
const cart = (files["src/cart.js"] ?? "").replace("sum + line.price", "sum + line.price * line.count");
const CRITERIA = [
  "A customer finds a tea by any part of its name.",
  "Only the owner sees what the shop itself pays for a tea.",
  "Carts that nobody touched for 30 days are deleted, and no others.",
  "Ten or more of the same tea cost a tenth less, to the cent.",
];
const LAST = CRITERIA[3] ?? "";

/** What Weaver writes. The catalogue is most of the 2,000 lines, and nobody has to read it. */
const CATALOGUE = `
const places = ["Assam", "Ceylon", "Darjeeling", "Fujian", "Kagoshima", "Nilgiri", "Shizuoka", "Taiwan", "Uji", "Yunnan"];
const kinds = ["black", "green", "white", "oolong", "smoked black", "roasted green", "jasmine", "breakfast"];
const grades = ["spring harvest", "summer harvest", "autumn harvest", "whole leaf", "broken leaf"];
const teas = places.flatMap((p, i) => kinds.flatMap((k, j) => grades.map((g, n) => ({ name: \`\${p} \${k}, \${g}\`, price: 325 + 35 * i + 45 * j + 10 * n, cost: 150 + 15 * i + 20 * j + 5 * n }))));
teas.unshift({ name: "Green tea", price: 450, cost: 210 }, { name: "Black tea", price: 380, cost: 160 });
require("node:fs").writeFileSync("src/catalogue.json", JSON.stringify(teas, null, 2) + "\\n");
`;
const FIND = `/** Teas with every word that the customer typed somewhere in their name. */
export function find(teas, typed) {
  const words = typed.toLowerCase().split(/\\s+/).filter(Boolean);
  return teas.filter((tea) => words.every((w) => tea.name.toLowerCase().includes(w)));
}
/** What a visitor may know about a tea. What the shop itself pays is for the owner. */
export function visible(tea, admin) {
  const { cost, ...rest } = tea;
  return admin ? tea : rest;
}
`;
const SAVED = `const DAY = 24 * 60 * 60 * 1000;
/** Deletes carts that nobody touched for 30 days. */
export function deleteOld(carts, now) {
  for (const [id, cart] of Object.entries(carts)) if (now - cart.touched > 30 * DAY) delete carts[id];
  return carts;
}
`;
const TESTS = `import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { find, visible } from "../src/find.js";
import { deleteOld } from "../src/saved.js";

const teas = JSON.parse(readFileSync("src/catalogue.json", "utf8"));
const DAY = 24 * 60 * 60 * 1000;

test("every part of every name finds its tea", () => {
  for (const tea of teas) for (const word of tea.name.split(" ")) assert.ok(find(teas, word.slice(1)).includes(tea), word);
});
test("visitors never get the cost of any tea", () => {
  for (const tea of teas) {
    assert.equal("cost" in visible(tea, false), false);
    assert.equal(visible(tea, true).cost, tea.cost);
  }
});
test("a cart goes after 30 days, and not a moment earlier", () => {
  for (let days = 0; days < 60; days++) {
    const left = deleteOld({ a: { touched: 0 }, b: { touched: days * DAY } }, days * DAY);
    assert.deepEqual(Object.keys(left), days > 30 ? ["b"] : ["a", "b"]);
  }
});
`;
const SCENE = `  "a customer looks for a smoked tea": async ({ page, say }) => {
    await say("The customer wants a smoked tea from Yunnan");
    const search = page.getByPlaceholder("Search all teas");
    if (!(await search.count())) {
      await say("There are two teas, and nothing to search with");
      return "Two teas, and no search.";
    }
    await search.pressSequentially("smoked yun", { delay: 90 });
    await say("Two half words are enough");
    return \`Found: \${await page.locator("#teas li").count()} teas\`;
  },
};
`;
const PAGE = (files["index.html"] ?? "")
  .replace('  <ul id="teas"></ul>', '  <input id="search" placeholder="Search all teas">\n  <ul id="teas"></ul>')
  .replace("  #total {", "  #search { font: inherit; width: 100%; box-sizing: border-box; padding: .5rem .8rem; border-radius: 6px; border: 1px solid #b9ad97; }\n  #total {")
  .replace(/ {2}const teas = .*\n/, '  import { find, visible } from "./src/find.js";\n  const teas = (await (await fetch("src/catalogue.json")).json()).map((tea) => visible(tea, false));\n')
  .replace('  document.querySelector("#teas").replaceChildren(\n    ...teas.map(', '  const list = (typed) => document.querySelector("#teas").replaceChildren(\n    ...find(teas, typed).slice(0, 5).map(')
  .replace("  );\n  draw();", '  );\n  document.querySelector("#search").oninput = (e) => list(e.target.value);\n  list("");\n  draw();');
const TOTAL = "sum + line.price * line.count, 0";
const LESS = "sum + line.price * line.count * (line.count >= 10 ? 0.9 : 1), 0";
const EVERY = "ten or more cost a tenth less, for every tea and up to 200 of it";
const PROOF = `
test("${EVERY}", () => {
  const teas = JSON.parse(readFileSync("src/catalogue.json", "utf8"));
  for (const price of new Set(teas.map((t) => t.price)))
    for (let count = 1; count <= 200; count++) {
      const whole = price * count;
      // In whole cents, so that no rounding of the test hides one of the shop.
      const right = count < 10 ? whole : Math.floor((whole * 9 + 5) / 10);
      assert.equal(total([{ price, count }]), right, \`\${count} of \${price}\`);
    }
});
`;
const write = (path: string, text: string): [string, object] => run(`cat > ${path} <<'END_OF_FILE'\n${text}END_OF_FILE`);

test.use({ full: false });
test("a reviewer decides on proof before code", { tag: "@film" }, async ({ page, request, browser }) => {
  const ivo = await member(browser, "Ivo Brandt");
  const shop = await openShop(request, "shopfront", { "src/cart.js": cart });
  const { boss, repo } = shop;
  await boss.use("access_give", { place: "team:shopfront", to: { member: ivo.id }, level: "write" });
  await boss.use("access_give", { place: `repo:${repo}`, to: { member: ivo.id }, level: "write" });
  await asSam(request, "code_set_rule", { repo, rule: { pattern: "main", push: "nobody", checks: ["test"], approvals: 1 }, reason: "A person reads what is worth reading." });

  const ticketIn = (told: string) => after(told.slice(told.lastIndexOf("Build what")), /ticket:([a-z0-9]+)/);
  const clone = "git clone -q $FORGE_URL/git/$FORGE_ORG/shopfront .";
  let found = "";
  const says = new Cast(boss, "shopfront-large", [
    {
      when: "You are asked to supply evidence that the claim",
      says: [
        // Its machine has the version already that the claim is about.
        { thought: "Every price of the catalogue with every count can be tried. That is stronger than examples.", uses: [plan("Try to show that it is wrong", "Repair what that finds", "Link it to the claim"), run(`git fetch -q origin shopfront && git checkout -q -B shopfront FETCH_HEAD && sed -i '1a import { readFileSync } from "node:fs";' test/cart.test.js && cat >> test/cart.test.js <<'END_OF_FILE'\n${PROOF}END_OF_FILE\nnode --test 2>&1 | tail -30`)] },
        (last) => {
          found = last;
          return { thought: "It is wrong for some: half a cent is left. The sum has to be rounded.", uses: [plan("✓ Try to show that it is wrong", "Repair what that finds", "Link it to the claim"), ["edit", { path: "src/cart.js", old: LESS, new: "sum + Math.round((line.price * line.count * (line.count >= 10 ? 9 : 10)) / 10), 0" }], run("node --test 2>&1 | tail -12")] };
        },
        { uses: [run("git commit -qam 'Round the reduction to whole cents, and try every price and count' && git push -q origin HEAD")] },
        (_, told) => ({ uses: [use("evidence.link", { repo, claim: after(told, /that the claim (\S+) in/), check: `JUnit/${EVERY}`, reading: "For every price in the catalogue and 1 to 200 of one tea: below ten the full price, from ten on nine tenths of it, rounded to a cent." })] }),
        { uses: [["finish", { outcome: "done", summary: "It was wrong for some prices: half a cent was left over. I repaired that. A test now tries every price in the catalogue with 1 to 200 of a tea. It does not try different teas together.", tests: "passed" }]] },
      ],
    },
    {
      when: "You turn a ticket into a small, finished pull request.",
      says: [
        (_, told) => ({ uses: [use("tickets.claim", { ticket: ticketIn(told) }), run(`${clone} && git checkout -q -b shopfront`)] }),
        { uses: [run(`node <<'END_OF_FILE'\n${CATALOGUE}END_OF_FILE\nwc -l src/catalogue.json`), write("src/find.js", FIND), write("src/saved.js", SAVED), write("test/catalogue.test.js", TESTS), write("index.html", PAGE), ["edit", { path: "src/cart.js", old: TOTAL, new: LESS }], ["edit", { path: "src/cart.js", old: "/** What the customer pays, in cents. */", new: "/** What the customer pays, in cents. Ten or more of the same tea cost a tenth less. */" }], ["edit", { path: "film/scenes.js", old: "  },\n};\n", new: `  },\n${SCENE}` }]] },
        { uses: [run("node --test 2>&1 | tail -12 && git add -A && git commit -qm 'Sell every tea, and find it' && git push -q origin HEAD")] },
        (_, told) => ({ uses: [use("pulls.create", { unsure: { tried: ["Searching on the server, which was slower than doing it on the page"], assumed: ["Ten of the same tea count, not ten teas in all"] }, repo, branch: "shopfront", title: "Sell all our teas, with a search", description: "The page had two teas. Now it has the whole catalogue and a search. Ten or more of the same tea cost less.", closes: [ticketIn(told)] })] }),
        (last) => ({ uses: [use("evidence.view", { on: `pull:${after(plain(last), /"id":\s*(\d+)/)}` })] }),
        (last) => {
          const [one, two, three] = claimsIn(last, CRITERIA);
          return {
            uses: [
              use("evidence.link", { repo, claim: one, check: "film/a customer looks for a smoked tea, after", reading: "A customer types two half words, and sees the smoked teas from Yunnan." }),
              use("evidence.link", { repo, claim: two, check: "JUnit/visitors never get the cost of any tea", reading: "For every tea in the catalogue, a visitor gets no cost and the owner does." }),
              use("evidence.link", { repo, claim: three, check: "JUnit/a cart goes after 30 days, and not a moment earlier", reading: "For every age from 0 to 59 days: older than 30 goes, and anything else stays." }),
            ],
          };
        },
        { uses: [["finish", { outcome: "done", summary: "All our teas are for sale. Three criteria are shown. For the price of ten or more I only say it, without a check.", tests: "passed" }]] },
      ],
    },
  ]);
  await says.start();
  const { agent } = await readyMade(boss, "ticket-to-pull", { team: "team:shopfront", repo: `repo:${repo}` }, equipped("shopfront-large", "Weaver"), (text) => text.replace(/^reach = .*\n/m, "").replace(/^\[may\]$/m, '[may]\nreach = ["registry.npmjs.org"]'));
  const ticket = (await boss.use("tickets_create", { team: "shopfront", title: "Sell all our teas on the page", description: "We have hundreds of teas and show two. People should find the others.", criteria: CRITERIA })).id as string;
  const runner = await Runner.start(boss, "org");
  try {
    await boss.use("tickets_update", { ticket, assignee: agent });
    await eventually(async () => (await boss.use("pulls_list", { repo })).items.length, 120).toBe(1);
    const { items: [made] } = await boss.use("pulls_list", { repo });
    const pull = made.pull.id as number;
    const now = async () => boss.use("evidence_view", { on: `pull:${pull}`, _request: { full: true } });
    await eventually(async () => (await now()).claims.filter((c: { standing: { supported: boolean } }) => c.standing.supported).length, 120).toBe(3);
    const before = await now();
    expect(before.added + before.removed).toBeGreaterThan(2000);
    expect(before.critical.shown.map((p: { name?: string }) => p.name).sort()).toEqual(["deleteOld", "total", "visible"]);

    await page.context().addCookies(ivo.cookies);
    await open(page, `pulls/${pull}`);
    await expect(page.getByText("3 of 4 claims are supported on this version.")).toBeVisible();
    begin(page);
    await say(page, "Ivo has to review a change of more than 2,000 lines. He does not start with the code.");
    const claimed = page.getByRole("heading", { name: "Claims", exact: true });
    await claimed.evaluate((e) => e.scrollIntoView({ block: "start", behavior: "smooth" }));
    await say(page, "First comes what was asked for, and the proof for each point. Three of four have some.");
    const claims = page.getByRole("listitem").filter({ has: page.getByRole("heading", { level: 3 }) });
    const play = page.getByRole("button", { name: "Play both" }).first();
    await play.evaluate((e) => e.scrollIntoView({ block: "end" }));
    await page.mouse.move(700, 350);
    await page.mouse.wheel(0, 90);
    // Both have to be there before they play.
    await expect.poll(() => page.locator("video").evaluateAll((all) => all.slice(0, 2).every((v) => (v as HTMLVideoElement).readyState >= 2))).toBe(true);
    await play.click();
    await say(page, "Before and after, side by side. Now a customer can search all the teas.");
    await page.waitForTimeout(filming ? 2500 : 0);
    const critical = page.locator("#critical-code");
    await critical.scrollIntoViewIfNeeded();
    await critical.locator("summary, button").first().click();
    await expect(page.locator(".critical")).toHaveCount(3);
    await critical.evaluate((e) => e.scrollIntoView({ block: "start", behavior: "smooth" }));
    await say(page, "Of all that code, three pieces are worth his eyes: money, access, and deleting data.");
    await page.mouse.move(700, 400);
    for (let i = 0; i < 8; i++) {
      await page.mouse.wheel(0, 55);
      await page.waitForTimeout(filming ? 250 : 0);
    }
    await page.waitForTimeout(filming ? 2000 : 0);

    const row = claims.filter({ hasText: LAST }).first();
    await row.scrollIntoViewIfNeeded();
    await say(page, "The new price for ten or more has no proof. This is about money, so Ivo asks for some.");
    await row.getByRole("button", { name: "More for this claim" }).click();
    await page.getByRole("menuitem", { name: "Ask for stronger evidence" }).click();
    const form = page.getByRole("dialog");
    await form.getByRole("combobox", { name: "Who should supply it" }).selectOption({ label: "Weaver" });
    await form.getByRole("textbox", { name: "What is missing" }).fill("Is this right for every price, to the cent?");
    await form.getByRole("button", { name: "Ask for stronger evidence" }).click();
    await say(page, "The agent that wrote the change goes back to work on it.");
    await quick(page, () => expect(page.getByText("All 4 claims are supported on this version.")).toBeVisible({ timeout: 180_000 }));
    expect(found).toContain(`✖ ${EVERY}`);
    await expect(row).toContainText("rounded to a cent");
    await row.scrollIntoViewIfNeeded();
    await say(page, "The agent tried every price, found a sum that was half a cent off, and repaired it. The test stays.");
    await page.getByRole("button", { name: /^Approve/ }).first().click();
    await page.getByRole("dialog").getByRole("textbox").fill("Clear, and the price is shown for every tea now.");
    await page.getByRole("dialog").getByRole("button", { name: /^Approve/ }).click();
    await expect.poll(async () => (await boss.use("pulls_get", { pull })).approvals.filter((a: { not: string | null }) => a.not === null).length).toBe(1);
    await say(page, "Ivo approves. He decided on proof and three short pieces of code, and not on 2,000 lines.");
  } finally {
    runner.stop();
    await says.stop();
  }
});
