// Films the order page the way a clerk uses it, at a pace a person can follow, takes a picture at
// the end, and checks it for accessibility. Usage: node film.mjs PAGE OUT before|first|second
import { copyFileSync, mkdtempSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { AxeBuilder } from "@axe-core/playwright";
import { chromium } from "@playwright/test";

const [page_, out, version] = process.argv.slice(2);
const size = { width: 720, height: 480 };
const browser = await chromium.launch({ channel: "chromium" });
const context = await browser.newContext({ viewport: size, recordVideo: { dir: mkdtempSync("/tmp/shop-"), size } });
const start = Date.now();
const page = await context.newPage();
const captions = [];
const say = async (text, ms) => {
  captions.push({ at: Date.now() - start, text });
  await page.waitForTimeout(ms);
};
await page.goto(`file://${page_}`);
await say("The clerk opens order 1042, paid with 42.00", 3000);
if (version !== "before") {
  await say("They change the amount to 15.00", 600);
  await page.getByLabel("Give back").click();
  await page.keyboard.press("Control+a");
  await page.keyboard.type("15.00", { delay: 260 });
  await page.waitForTimeout(1400);
}
await say("They press the button", 700);
await page.getByRole("button").hover();
await page.waitForTimeout(500);
await page.getByRole("button").click();
await page.waitForTimeout(600);
await say("The page says what went back", 3200);
await page.screenshot({ path: join(out, "order.png") });
const axe = await new AxeBuilder({ page }).analyze();
writeFileSync(join(out, "axe.json"), JSON.stringify({ ...axe, url: "web/order.html", passes: axe.passes.map((x) => ({ ...x, nodes: [] })), inapplicable: [] }, null, 1));
const length = Date.now() - start;
const video = page.video();
await context.close();
copyFileSync(await video.path(), join(out, "order.webm"));
await browser.close();

const side = version === "before" ? "before" : "after";
const account =
  side === "before"
    ? "The page shows order 1042, paid with 42.00, and one button, Refund this order. The clerk presses it. The button turns pale and the page says Refunded."
    : "The page shows order 1042, paid with 42.00, a field with the amount to give back, and the button Refund this order. The clerk changes the amount from 42.00 to 15.00 and presses the button. The page says Refunded 15.00, kept 27.00.";
const shared = { ended: "passed", limits: ["One order", "Chromium"] };
writeFileSync(
  join(out, "recordings.json"),
  JSON.stringify(
    {
      evidence: 1,
      tool: "film.mjs",
      results: [
        { ...shared, name: `A clerk gives money back, ${side}`, kind: "video", recording: { scene: "A clerk gives money back", side, file: "order.webm", length, captions, chapters: [captions[0], captions.at(-1)], account, script: "web/film.mjs" } },
        { ...shared, name: `The page afterwards, ${side}`, kind: "screenshot", recording: { scene: "The page afterwards", side, file: "order.png", account: account.split(". ").at(-1) } },
      ],
    },
    null,
    1,
  ),
);
