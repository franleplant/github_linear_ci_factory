// Films every scene against the shop in a folder: node film/film.js FOLDER before|after OUT
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { join } from "node:path";
import { chromium } from "playwright";
import { scenes } from "./scenes.js";

const [folder, side, out] = process.argv.slice(2);
const kinds = { html: "text/html", js: "text/javascript" };
const shop = createServer((request, response) => {
  const path = request.url === "/" ? "/index.html" : request.url;
  try {
    const body = readFileSync(join(folder, path));
    response.setHeader("content-type", kinds[path.split(".").pop()] ?? "text/plain");
    response.end(body);
  } catch {
    response.statusCode = 404;
    response.end();
  }
}).listen(0, "127.0.0.1");
await new Promise((ready) => shop.on("listening", ready));

mkdirSync(out, { recursive: true });
const size = { width: 720, height: 540 };
const browser = await chromium.launch();
const results = [];
for (const [scene, play] of Object.entries(scenes)) {
  const context = await browser.newContext({ viewport: size, recordVideo: { dir: "/tmp/film", size } });
  const began = Date.now();
  const page = await context.newPage();
  const captions = [];
  const say = async (text) => {
    captions.push({ at: Date.now() - began, text });
    await page.waitForTimeout(1600);
  };
  await page.goto(`http://127.0.0.1:${shop.address().port}/`);
  const account = await play({ page, say });
  await page.waitForTimeout(1600);
  const length = Date.now() - began;
  const file = `${scene.replaceAll(" ", "-")}-${side}.webm`;
  await context.close();
  copyFileSync(await page.video().path(), join(out, file));
  const recording = { scene, side, file, length, captions, account, script: "film/scenes.js" };
  results.push({ name: `${scene}, ${side}`, kind: "video", ended: "passed", limits: ["Chromium"], recording });
}
writeFileSync(join(out, `film-${side}.json`), JSON.stringify({ evidence: 1, tool: "film", results }));
await browser.close();
shop.close();
