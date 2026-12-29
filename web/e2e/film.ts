// Tests and films from the same script. `scripts/check.sh e2e` runs every script at full speed.
// `scripts/record.sh` runs those tagged @film at a pace a person can follow: the pointer is seen
// moving, text is typed, each change stays on screen, and captions say what is happening.
import { mkdirSync, writeFileSync } from "node:fs";
import { relative } from "node:path";
import { type Locator, type Page, test as base, expect } from "@playwright/test";
import type { EvidenceKind, EvidenceRecording } from "../src/api/ops.gen";

export { expect };
const filming = process.env.RECORD === "1";
/** Where the parts of the tour go, which scripts/tour.sh joins into one film. */
const tour = process.env.TOUR;

const pace = {
  move: 700,
  beforeClick: 250,
  afterChange: 1500,
  key: 55,
  end: 3000,
  /** Long enough to read a caption aloud without hurry, and then look at the page. */
  read: (text: string) => Math.max(2200, 900 + text.length * 60),
};

type Stage = { x: number; y: number; caption: string; captions: { at: number; text: string }[]; began: number; /** When the first page opened. */ opened?: number };
const stages = new WeakMap<Page, Stage>();
const stageOf = (page: Page): Stage => {
  const stage = stages.get(page) ?? { x: 640, y: 420, caption: "", captions: [], began: Date.now() };
  stages.set(page, stage);
  return stage;
};
const wait = (page: Page, ms: number) => page.waitForTimeout(ms);

type Drawing = Stage & { pressed?: boolean; menu?: { x: number; y: number; width: number; options: string[]; chosen: string } };

/** Draws the pointer and the caption over the page, where tests and the page cannot see them. */
async function draw(page: Page, drawing: Drawing): Promise<void> {
  for (let tries = 0; ; tries++) {
    try {
      await page.waitForFunction(() => document.body);
      return await drawNow(page, drawing);
    } catch (e) {
      // The click before this may be loading another page, which ends what runs in this one.
      if (tries === 5 || !/context was destroyed|navigat/i.test(String(e))) throw e;
      await page.waitForLoadState("domcontentloaded");
    }
  }
}

async function drawNow(page: Page, drawing: Drawing): Promise<void> {
  await page.evaluate((d) => {
    type Host = HTMLElement & { inside?: ShadowRoot };
    if (!document.documentElement) throw new Error("Still navigating: the new page is empty.");
    let host = document.getElementById("film") as Host | null;
    if (!host) {
      host = document.createElement("div") as Host;
      host.id = "film";
      host.ariaHidden = "true";
      host.popover = "manual";
      host.style.cssText = "position:fixed;inset:0;width:100%;height:100%;margin:0;padding:0;border:0;background:none;pointer-events:none;overflow:hidden";
      host.inside = host.attachShadow({ mode: "closed" });
      host.inside.innerHTML = `<style>
        #pointer { position:absolute; left:0; top:0; transition:transform 650ms cubic-bezier(.4,0,.2,1); filter:drop-shadow(0 1px 2px rgb(0 0 0/.45)); }
        #ring { position:absolute; left:-15px; top:-15px; width:34px; height:34px; border-radius:50%; background:#e2542a; opacity:0; transform:scale(.4); }
        #ring.on { opacity:.45; transform:scale(1); transition:all 160ms; }
        #caption { position:absolute; left:50%; bottom:84px; transform:translateX(-50%); width:max-content; max-width:min(760px,86%); padding:12px 20px; border-radius:10px; background:#15171a; color:#fff; font:500 19px/1.4 system-ui,sans-serif; text-align:center; text-wrap:balance; box-shadow:0 6px 24px rgb(0 0 0/.3); }
        #caption:empty { display:none; }
        /* Changes all the time, unseen, so that the browser never holds the last picture of a change back. */
        #beat { position:absolute; left:0; top:0; width:1px; height:1px; background:#888; animation:beat 400ms steps(2) infinite; }
        @keyframes beat { from { opacity:.01 } to { opacity:.05 } }
        #menu { position:absolute; padding:4px; border-radius:8px; background:#fff; color:#1d1c1a; font:14px/1.4 system-ui,sans-serif; box-shadow:0 8px 28px rgb(0 0 0/.3); }
        #menu:empty { display:none; }
        #menu div { padding:6px 10px; border-radius:5px; }
        #menu .chosen { background:#2443d0; color:#fff; }
      </style><div id="beat"></div><div id="menu"></div><div id="caption"></div>
      <div id="pointer"><div id="ring"></div><svg width="26" height="26" viewBox="0 0 24 24" style="position:relative"><path d="M3 2l7.5 18 2.6-7.4L20.5 10z" fill="#111" stroke="#fff" stroke-width="1.6" stroke-linejoin="round"/></svg></div>`;
      document.documentElement.append(host);
    }
    const inside = host.inside;
    if (!inside) return;
    // Again each time, to stay above a dialog that opened since.
    if (host.matches(":popover-open")) host.hidePopover();
    host.showPopover();
    const part = (id: string) => inside.getElementById(id) as HTMLElement;
    part("pointer").style.transform = `translate(${d.x}px,${d.y}px)`;
    part("ring").className = d.pressed ? "on" : "";
    part("caption").textContent = d.caption;
    // A dialog has its buttons and messages low on the screen, and nothing above it. Nor may a
    // caption hide what the page just said is wrong.
    const low = (e: Element) => e.getBoundingClientRect().bottom > innerHeight - 220 && e.getBoundingClientRect().top < innerHeight && e.textContent !== "";
    const above = document.querySelector(".overlay .modal:not(.wide)") ?? [...document.querySelectorAll('[role="alert"]')].find(low);
    part("caption").style.cssText = above ? "top:16px;bottom:auto" : "";
    const menu = part("menu");
    menu.replaceChildren(
      ...(d.menu?.options ?? []).map((name) => {
        const option = document.createElement("div");
        option.textContent = name;
        option.className = name === d.menu?.chosen ? "chosen" : "";
        return option;
      }),
    );
    // Above, while someone writes where the caption would be.
    const writing = document.activeElement?.matches("input, textarea") ? document.activeElement.getBoundingClientRect().bottom : 0;
    if (writing > innerHeight - 190) part("caption").style.cssText = "top:72px;bottom:auto";
    if (d.menu) menu.style.cssText = `left:${d.menu.x}px;top:${d.menu.y}px;width:${d.menu.width}px`;
  }, drawing);
}

type Reel = { frames: number[]; captions: { at: number; text: string }[]; quick: { from: number; to: number }[]; from: number; keep: () => void };
const reels = new WeakMap<Page, Reel>();
/** Keeps every picture that the browser draws, sharp and with its time. Playwright's own video is small and blurred. */
async function roll(page: Page, folder: string): Promise<void> {
  mkdirSync(folder, { recursive: true });
  const session = await page.context().newCDPSession(page);
  const reel: Reel = { frames: [], captions: [], quick: [], from: Date.now(), keep: () => writeFileSync(`${folder}/reel.json`, JSON.stringify({ ...reel, to: Date.now() })) };
  reels.set(page, reel);
  session.on("Page.screencastFrame", ({ data, sessionId, metadata }) => {
    writeFileSync(`${folder}/${reel.frames.length}.jpg`, Buffer.from(data, "base64"));
    reel.frames.push((metadata.timestamp ?? Date.now() / 1000) * 1000);
    void session.send("Page.screencastFrameAck", { sessionId }).catch(() => undefined);
  });
  await session.send("Page.startScreencast", { format: "jpeg", quality: 92, maxWidth: 1920, maxHeight: 1080 });
}
/** The film of the tour begins here. What came before is left out. */
export function begin(page: Page): void {
  const reel = reels.get(page);
  if (reel) reel.from = Date.now();
}
/** Waits for something that takes long. The tour shows it faster, and says so. */
export async function quick<T>(page: Page, wait: () => Promise<T>): Promise<T> {
  const from = Date.now();
  const result = await wait();
  reels.get(page)?.quick.push({ from, to: Date.now() });
  return result;
}

/** Says what is happening, in one plain sentence, and leaves time to read it. */
export async function say(page: Page, caption: string): Promise<void> {
  if (!filming) return;
  const stage = stageOf(page);
  const reel = reels.get(page);
  if (reel) {
    // The tour has its captions below the picture.
    reel.captions.push({ at: Date.now(), text: caption });
    return wait(page, pace.read(caption));
  }
  stage.caption = caption;
  stage.captions.push({ at: Date.now() - stage.began, text: caption });
  await draw(page, stage);
  await wait(page, pace.read(caption));
}

/** Leaves a change on screen that nobody clicked for, such as one an agent made. */
export async function look(page: Page): Promise<void> {
  if (!filming) return;
  await draw(page, stageOf(page));
  await wait(page, pace.afterChange);
}

async function pointAt(target: Locator, options?: { timeout?: number }): Promise<void> {
  const page = target.page();
  const stage = stageOf(page);
  await target.scrollIntoViewIfNeeded(options);
  const box = await target.boundingBox();
  if (!box) return;
  stage.x = Math.round(box.x + Math.min(box.width / 2, 220));
  stage.y = Math.round(box.y + box.height / 2);
  await draw(page, stage);
  await wait(page, pace.move);
  await page.mouse.move(stage.x, stage.y);
  await draw(page, { ...stage, pressed: true });
  await wait(page, pace.beforeClick);
}

/** Slows down what scripts already do, so that they need no pacing of their own. */
function slowDown(page: Page): void {
  // A new page starts without the pointer and caption. If it has gone again already, so be it.
  page.on("domcontentloaded", () => void drawNow(page, stageOf(page)).catch(() => undefined));
  const locators = Object.getPrototypeOf(page.locator("body")) as Locator & { paced?: boolean };
  if (!locators.paced) {
    locators.paced = true;
    const { click, dblclick, check, uncheck, fill, selectOption, press } = locators;
    const afterwards = async (target: Locator) => look(target.page());
    for (const [name, act] of Object.entries({ click, dblclick, check, uncheck })) {
      Object.assign(locators, {
        async [name](this: Locator, ...options: never[]) {
          const [{ timeout } = {}] = options as { timeout?: number }[];
          await pointAt(this, timeout === undefined ? {} : { timeout });
          await (act as (...o: never[]) => Promise<void>).apply(this, options);
          await afterwards(this);
        },
      });
    }
    locators.fill = async function (this: Locator, value, options) {
      await pointAt(this);
      await fill.call(this, "", options);
      await draw(this.page(), stageOf(this.page()));
      // Nobody types a password or a token by hand. A date is typed in the order of the reader's
      // own country, which is not the order of its value.
      if (["password", "date"].includes((await this.getAttribute("type")) ?? "")) await fill.call(this, value, options);
      else await this.pressSequentially(value, { delay: pace.key });
      await draw(this.page(), stageOf(this.page()));
      await wait(this.page(), 500);
    };
    locators.selectOption = async function (this: Locator, values, options) {
      await pointAt(this);
      // The browser's own list of choices is not part of a recording, so draw one.
      const wanted = typeof values === "string" ? values : values && "label" in values ? values.label : undefined;
      const all = await this.locator("option").evaluateAll((o) => o.map((e) => [(e as HTMLOptionElement).value, e.textContent ?? ""] as const));
      const chosen = all.find(([value, label]) => value === wanted || label === wanted)?.[1] ?? "";
      const box = await this.boundingBox();
      if (box) {
        const at = Math.max(0, all.findIndex(([, label]) => label === chosen) - 3);
        const choices = all.slice(at, at + 6).map(([, label]) => label);
        await draw(this.page(), { ...stageOf(this.page()), menu: { x: box.x, y: box.y + box.height + 4, width: box.width, options: choices, chosen } });
        await wait(this.page(), 1300);
      }
      const result = await selectOption.call(this, values, options);
      await afterwards(this);
      return result;
    };
    locators.press = async function (this: Locator, key, options) {
      await press.call(this, key, options);
      await afterwards(this);
    };
  }
  const press = page.keyboard.press.bind(page.keyboard);
  page.keyboard.press = async (key, options) => {
    await press(key, options);
    await look(page);
  };
  const goto = page.goto.bind(page);
  page.goto = async (url, options) => {
    stageOf(page).opened ??= Date.now();
    const response = await goto(url, options);
    await look(page);
    return response;
  };
}

/** What a film shows, in the evidence format (docs/EVIDENCE.md), so that the product can play it with its captions. */
function described(page: Page, title: string, file: string): { evidence: 1; tool: string; results: { name: string; kind: EvidenceKind; ended: "passed"; recording: EvidenceRecording }[] } {
  const { began, opened = began } = stageOf(page);
  const captions = stageOf(page).captions.map((c) => ({ ...c, at: Math.max(0, c.at - (opened - began)) }));
  const scene = title.replace("@film", "").trim();
  // SIDE=before is for filming the version before a change with the same script.
  const side = process.env.SIDE === "before" ? "before" : "after";
  const recording: EvidenceRecording = {
    scene,
    side,
    file: "film.mp4",
    length: Date.now() - opened,
    captions,
    account: captions.map((c) => c.text).join(" "),
    script: `web/${relative(process.cwd(), file)}`,
  };
  return { evidence: 1, tool: "Playwright film", results: [{ name: `${scene}, ${side}`, kind: "video", ended: "passed", recording }] };
}

const showEverything = () => {
  const prefs = JSON.parse(localStorage.getItem("prefs") ?? "{}");
  if (!("full" in prefs)) localStorage.setItem("prefs", JSON.stringify({ ...prefs, full: true, details: true }));
};

/**
 * Most scripts are about what is inside pages, and open them with all they hold, as for whoever chose
 * "Show everything right away". A script about what people find at first says `test.use({ full: false })`.
 */
export const test = base.extend<{ full: boolean; opened: undefined }>({
  full: [true, { option: true }],
  // Also for the other people a script brings in, each with a browser of their own.
  opened: [
    async ({ browser, full }, use) => {
      const newContext = browser.newContext;
      if (full)
        browser.newContext = async (...options) => {
          const context = await newContext.apply(browser, options);
          await context.addInitScript(showEverything);
          return context;
        };
      await use(undefined);
      browser.newContext = newContext;
    },
    { auto: true },
  ],
  page: async ({ page, full }, use, info) => {
    if (full) await page.addInitScript(showEverything);
    if (filming) {
      slowDown(page);
      stageOf(page);
      if (tour) await roll(page, `${tour}/${/[^/]+(?=\.spec)/.exec(info.file)?.[0]}`);
    }
    await use(page);
    reels.get(page)?.keep();
    if (tour) return;
    if (filming && info.status === "passed") {
      await look(page);
      await wait(page, pace.end);
      expect(stageOf(page).captions.length, "A film needs captions: use say(page, …) before each part").toBeGreaterThan(1);
      const words = info.title.replace("@film", "").toLowerCase().match(/[a-z0-9]+/g) ?? ["film"];
      const name = words.slice(0, 12).join("-");
      writeFileSync(info.outputPath("name.txt"), name);
      // From here back to when the first page opened. What comes before is cut.
      const { began, opened = began } = stageOf(page);
      writeFileSync(info.outputPath("seconds.txt"), String((Date.now() - opened) / 1000));
      writeFileSync(info.outputPath("film.json"), JSON.stringify(described(page, info.title, info.file), null, 2).replace("film.mp4", `${name}.mp4`));
    }
  },
});
