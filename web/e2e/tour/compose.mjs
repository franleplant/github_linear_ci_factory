// Joins the parts of the tour into one film: a card before each part, and captions below the picture.
// node web/e2e/tour/compose.mjs FOLDER OUT.mp4
import { spawn } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync, existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { chromium } from "playwright";

const [folder, out] = process.argv.slice(2);
const FPS = 30;
const FASTER = 8;
/** How fast it goes on once there was time to read the caption. */
const BRISK = 1.5;
const read = (text) => 900 + text.length * 50;
const parts = JSON.parse(readFileSync(new URL("parts.json", import.meta.url), "utf8"));
const work = mkdtempSync(join(tmpdir(), "tour-"));
const mark = `<svg viewBox="0 0 20 28" fill="none"><path d="M4 1.5h12" stroke="currentColor" stroke-width="2"/><path d="M10 2v13" stroke="currentColor" stroke-width="1.3"/><path d="M6.5 14.5h7v4.2L10 26.5l-3.5-7.8z" fill="currentColor"/></svg>`;
const font = readFileSync(new URL("../../node_modules/@fontsource-variable/geist/files/geist-latin-wght-normal.woff2", import.meta.url)).toString("base64");
const style = `<style>@font-face{font-family:G;src:url(data:font/woff2;base64,${font});font-weight:100 900}
*{box-sizing:border-box;margin:0}body{font-family:G,system-ui,sans-serif;background:#111213;color:#fff}
.strip{width:1920px;height:100px;display:grid;grid-template-columns:270px 1fr 270px;align-items:center;padding:0 36px}
.strip p{text-align:center;font-size:31px;line-height:1.25;font-weight:500;text-wrap:balance}
.strip span{font-size:20px;color:#9b9da1}.strip i{font-style:normal;justify-self:end;font-size:20px;color:#111213;background:#fff;border-radius:6px;padding:5px 12px;font-weight:600}
.card{width:1920px;height:1080px;display:flex;flex-direction:column;justify-content:center;padding:0 220px}
.card svg{height:120px;width:86px;margin-bottom:44px}.card small{font-size:32px;color:#9b9da1;margin-bottom:22px}
.card h1{font-size:104px;font-weight:600;letter-spacing:-.035em;line-height:1.05}.card h2{font-size:42px;font-weight:400;color:#c4c6c9;margin-top:32px;line-height:1.4;max-width:1350px;text-wrap:pretty}</style>`;

const browser = await chromium.launch({ channel: "chromium" });
const page = await browser.newPage({ viewport: { width: 1920, height: 1080 } });
const safe = (t) => t.replaceAll("&", "&amp;").replaceAll("<", "&lt;");
let made = 0;
async function draw(html, height) {
  await page.setContent(style + html);
  await page.evaluate(() => document.fonts.ready);
  const path = join(work, `${made++}.${height === 1080 ? "jpg" : "png"}`);
  await page.screenshot({ path, clip: { x: 0, y: 0, width: 1920, height }, ...(height === 1080 ? { type: "jpeg", quality: 95 } : {}) });
  return path;
}
const run = (args, feed) =>
  new Promise((done, fail) => {
    const p = spawn("ffmpeg", ["-v", "error", "-y", ...args], { stdio: ["pipe", "inherit", "inherit"] });
    p.on("close", (code) => (code ? fail(new Error(`ffmpeg ${code}`)) : done()));
    if (feed) feed(p.stdin).catch(fail);
    else p.stdin.end();
  });
const coded = ["-c:v", "libx264", "-preset", "medium", "-crf", "18", "-pix_fmt", "yuv420p", "-r", String(FPS)];
const pieces = [];
const chapters = [];
let at = 0;
async function card(html, seconds) {
  const path = await draw(`<div class="card">${html}</div>`, 1080);
  const piece = join(work, `piece-${pieces.length}.mp4`);
  await run(["-loop", "1", "-framerate", String(FPS), "-t", String(seconds), "-i", path, "-vf", `fade=in:0:9:color=0x111213,fade=out:st=${seconds - 0.3}:d=0.3:color=0x111213`, ...coded, piece]);
  pieces.push(piece);
  at += seconds;
}

await card(`${mark}<h1>${safe(parts.title)}</h1><h2>${safe(parts.about)}</h2>`, 5);
for (const [n, part] of parts.parts.entries()) {
  const dir = join(folder, part.file);
  if (!existsSync(join(dir, "reel.json"))) { console.log(`No ${part.file} yet`); continue; }
  const reel = JSON.parse(readFileSync(join(dir, "reel.json"), "utf8"));
  chapters.push({ at, name: part.name });
  await card(`<small>${n + 1} of ${parts.parts.length}</small><h1>${safe(part.name)}</h1>`, 2.4);
  // Which moment of the recording each picture of the film shows.
  const moments = [];
  const fast = (t) => reel.quick.some((q) => t >= q.from + 700 && t < q.to - 300 && q.to - q.from > 4000);
  const speed = (t) => {
    const q = reel.quick.find((q) => t >= q.from + 700 && t < q.to - 300 && q.to - q.from > 4000);
    // A long wait takes four seconds at most.
    if (q) return Math.max(FASTER, (q.to - q.from) / 5000);
    const said = reel.captions.findLast((c) => c.at <= t);
    return said && t > said.at + read(said.text) ? BRISK : 1;
  };
  const end = Math.min(reel.to, (reel.captions.at(-1)?.at ?? reel.to) + read(reel.captions.at(-1)?.text ?? "") + 2500);
  for (let t = reel.from; t < end; t += (1000 / FPS) * speed(t)) moments.push(t);
  const strips = new Map();
  let list = "";
  for (const t of moments) {
    const caption = reel.captions.findLast((c) => c.at <= t + 50)?.text ?? "";
    const key = `${caption}|${fast(t)}`;
    if (!strips.has(key)) strips.set(key, await draw(`<div class="strip"><span>${safe(part.name)}</span><p>${safe(caption)}</p>${fast(t) ? `<i>${Math.round(speed(t))}× faster</i>` : "<b></b>"}</div>`, 100));
    list += `file '${strips.get(key)}'\nduration ${1 / FPS}\n`;
  }
  writeFileSync(join(work, "strips.txt"), list);
  const piece = join(work, `piece-${pieces.length}.mp4`);
  const seconds = moments.length / FPS;
  await run(
    ["-f", "image2pipe", "-c:v", "mjpeg", "-framerate", String(FPS), "-i", "-", "-f", "concat", "-safe", "0", "-r", String(FPS), "-i", join(work, "strips.txt"),
      "-filter_complex", `[0:v]scale=1920:980,setsar=1,format=yuv420p[a];[1:v]scale=1920:100,setsar=1,format=yuv420p[b];[a][b]vstack=shortest=1,fade=in:0:9:color=0x111213,fade=out:st=${seconds - 0.3}:d=0.3:color=0x111213`, ...coded, piece],
    async (pipe) => {
      let i = 0;
      let held = -1;
      let bytes;
      for (const t of moments) {
        while (i + 1 < reel.frames.length && reel.frames[i + 1] <= t) i++;
        if (held !== i) { bytes = readFileSync(join(dir, `${i}.jpg`)); held = i; }
        if (!pipe.write(bytes)) await new Promise((r) => pipe.once("drain", r));
      }
      pipe.end();
    },
  );
  pieces.push(piece);
  at += seconds;
  console.log(`${part.file}: ${seconds.toFixed(1)} s`);
}
await card(`${mark}<h2 style="margin:0;color:#fff;font-size:54px">${safe(parts.end)}</h2><h2>${safe(parts.honest)}</h2>`, 7);
writeFileSync(join(work, "pieces.txt"), pieces.map((p) => `file '${p}'`).join("\n"));
let meta = ";FFMETADATA1\n";
for (const [i, c] of chapters.entries()) meta += `[CHAPTER]\nTIMEBASE=1/1000\nSTART=${Math.round(c.at * 1000)}\nEND=${Math.round((chapters[i + 1]?.at ?? at) * 1000)}\ntitle=${c.name}\n`;
writeFileSync(join(work, "meta.txt"), meta);
await run(["-f", "concat", "-safe", "0", "-i", join(work, "pieces.txt"), "-i", join(work, "meta.txt"), "-map_metadata", "1", "-c", "copy", "-movflags", "+faststart", out]);
await browser.close();
for (const c of chapters) console.log(`${Math.floor(c.at / 60)}:${String(Math.floor(c.at % 60)).padStart(2, "0")} ${c.name}`);
console.log(`${out}: ${at.toFixed(0)} s, work in ${work}`);
