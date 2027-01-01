// Finding every view there is, by following links as a person would.
import { globSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import type { BrowserContext, CDPSession, Page, Request } from "@playwright/test";
import { expect, test } from "./film";
import { open, org, signIn } from "./product";

/** How many requests this sign-in has left at once, as the server said last (MCP-15). */
let left = Number.POSITIVE_INFINITY;
const heard = new WeakSet<BrowserContext>();
/**
 * Several scripts go through all views at the same time with one sign-in, and faster than any person. So
 * each waits while little is left, as every program is told to.
 */
export async function pause(page: Page): Promise<void> {
  const context = page.context();
  if (!heard.has(context)) {
    heard.add(context);
    context.on("response", (r) => {
      const said = /;r=(\d+)/.exec(r.headers().ratelimit ?? "")?.[1];
      if (said) left = Number(said);
    });
  }
  // The others go on meanwhile, so this is longer than it would take alone.
  if (left < 500) await page.waitForTimeout((500 - left) * 30);
}
/** Longer than anything takes on one page, also with others at work beside it. */
const STILL = 5 * 60_000;
const watched = new WeakMap<Page, NodeJS.Timeout>();
const inside = new WeakMap<Page, CDPSession>();
/** Has Chromium say where the script of this page is, if it ever stops answering. All pages take a quarter longer with it. */
export async function explain(page: Page): Promise<void> {
  const session = await page.context().newCDPSession(page);
  await session.send("Debugger.enable");
  inside.set(page, session);
}
async function busyWith(page: Page): Promise<string> {
  const session = inside.get(page);
  if (!session) return "";
  const stopped = new Promise<string>((says) =>
    session.once("Debugger.paused", ({ callFrames }) => says(callFrames.slice(0, 12).map((f) => `${f.functionName || "?"} ${f.url.split("/").at(-1)}:${f.location.lineNumber + 1}:${f.location.columnNumber}`).join(", "))),
  );
  void session.send("Debugger.pause").catch(() => undefined);
  const where = await Promise.race([stopped, new Promise<string>((r) => setTimeout(r, 3000, ""))]);
  return where ? ` Its script is at ${where}.` : ` No script runs in it. ${await atWork()}`;
}
/** Whether the browser itself is busy with a page or waits for something: how long each of its processes for pages worked in two seconds. */
async function atWork(): Promise<string> {
  const worked = () =>
    new Map(
      globSync("/proc/[0-9]*/cmdline").flatMap((file) => {
        try {
          if (!readFileSync(file, "utf8").includes("--type=renderer")) return [];
          // After the name, which can have spaces: the state first, the ticks of 10 ms in and for the program twelfth and thirteenth.
          const said = readFileSync(file.replace("cmdline", "stat"), "utf8").split(") ").at(-1)?.split(" ") ?? [];
          return [[file.split("/")[2], { state: said[0], ticks: Number(said[11]) + Number(said[12]) }] as const];
        } catch {
          return []; // It ended meanwhile.
        }
      }),
    );
  const before = worked();
  await new Promise((r) => setTimeout(r, 2000));
  const all = [...worked()].map(([id, { state, ticks }]) => `${id} ${state} ${(ticks - (before.get(id)?.ticks ?? ticks)) * 10} ms`);
  return `The browser's processes for pages, and how long each worked in 2 s: ${all.join(", ")}.`;
}
/**
 * Closes a page that stands still, after saying which one it is. What waited for it then fails, and names the
 * step it was at. Otherwise it waits until the time for all pages is over, and nobody learns where.
 */
function watch(page: Page, path: string): void {
  if (!watched.has(page)) page.once("close", () => clearTimeout(watched.get(page)));
  clearTimeout(watched.get(page));
  const still = async () => {
    const answer = await Promise.race([page.evaluate(() => document.readyState).catch(String), new Promise((r) => setTimeout(r, 5000, "nothing"))]);
    console.log(`${path} stood still for ${STILL / 60_000} minutes. Asked for its state, it says: ${answer}.${answer === "nothing" ? await busyWith(page) : ""}`);
    await page.close();
  };
  watched.set(page, setTimeout(() => void still(), STILL));
}
/** Opens an address inside the organization. */
export async function visit(page: Page, path: string): Promise<void> {
  watch(page, path);
  await pause(page);
  await open(page, path);
}

/** At most this many pages of one shape, such as `tickets/t/…`, because the rest are alike. */
const ALIKE = 4;
/** What pages have in common that show the same thing about different parents: `code/…/files` and the kind of file. */
export const shape = (path: string): string => {
  const [area, , what] = path.split("/");
  return what ? `${area}/*/${what} ${/\.\w+$/.exec(path)?.[0] ?? ""}` : path;
};
/** What is no page of the product as a member sees it, and why. */
const APART: Record<string, string> = {
  "tickets send/:team": "for people outside the organization, without the menu around it",
  "tickets send/:team/sent": "for people outside the organization, without the menu around it",
  "programs new": "only a program that asks for access leads there",
  "agents w/:id": "leads on to the workflow",
};
/** Every kind of page that the areas declare, such as `tickets proposal/:id`. */
const kinds = globSync("src/areas/*/area.ts*").flatMap((file) => {
  const area = /^ {2}path: "([^"]+)"/m.exec(readFileSync(file, "utf8"))?.[1];
  return globSync(`${dirname(file)}/*.tsx`).flatMap((f) =>
    [...readFileSync(f, "utf8").matchAll(/<Route path="([^"]*)" element=\{<(\w+)/g)].flatMap(([, path = "", to]) => {
      // One that leads on to another is no page.
      if (!area || path === "*" || to === "Navigate" || `${area} ${path}` in APART) return [];
      const like = path.replace(/^\//, "").replaceAll(/\/:\w+\?/g, "(/[^/]*)?").replaceAll(/:\w+\?/g, "[^/]*").replaceAll(/:\w+/g, "[^/]+").replace("/*", "(/.*)?");
      return [{ name: `${area} ${path}`, like: new RegExp(`^${area}/(.*/)?${like}$`), exact: path.split("/").filter((x) => x && !/^[:*]/.test(x)).join("/").length, deep: path.split("/").length }];
    }),
  );
});
/** Which kind of page an address leads to: the one that says the most about it. */
const kind = (path: string) => kinds.filter((k) => k.like.test(path)).sort((a, b) => b.exact - a.exact || b.deep - a.deep)[0]?.name;
/** What a page has in common with others that are alike. A list is not like its settings, although one route has both. */
const alikeAs = (path: string) => {
  const what = kind(path);
  if (!what) return shape(path);
  const last = path.split("/").at(-1) ?? "";
  return `${what} ${/:(view|tab)\??$/.test(what) && !/\d/.test(last) ? last : (/\.\w+$/.exec(path)?.[0] ?? "")}`;
};

/** Only the views of one area, such as `pulls`, for whoever works on that. */
const only = process.env.VIEWS ?? "";
type View = { path: string; reads: string[] };
/** Each run has an address of its own, so this never holds what another run found. */
const kept = join(tmpdir(), `plumbline-views-${new URL(process.env.E2E_URL ?? "http://none:0").port}.json`);

/**
 * Every view there is, as found once for all checks of them. Leaves the page signed in. The caller
 * then has as long as they take, `each` milliseconds for one: more areas mean more views, and only
 * a view that is slow by itself should fail.
 */
export async function views(page: Page, each = 5_000): Promise<View[]> {
  await signIn(page);
  const all = JSON.parse(readFileSync(kept, "utf8")) as View[];
  test.setTimeout(60_000 + all.length * each);
  return all.filter((v) => v.path.startsWith(only));
}

/** What every page reads, for the menu around it. */
export function menuReads(): string[] {
  const all = JSON.parse(readFileSync(kept, "utf8")) as View[];
  return all[0]?.reads.filter((op) => all.every((v) => v.reads.includes(op))) ?? [];
}

export async function settle(page: Page): Promise<void> {
  // Every view has one, and an address that leads on to another shows nothing for a moment.
  // Which page it is, because a check of all of them would not say.
  const where = new URL(page.url()).pathname;
  await expect(page.locator("#main h1").first(), `${where} has a heading`).toBeVisible();
  // A closed part begins to load when it is opened. Some addresses open a dialog, which stands beside the page.
  await expect(page.locator(':is(#main, [role="dialog"]) [data-state="loading"]').filter({ visible: true }), `${where} still loads`).toHaveCount(0);
  // An editor shows what the server thinks of a draft a moment later.
  await expect(page.locator('#main [role="group"][aria-busy="true"]')).toHaveCount(0);
  // A page whose code is still on its way shows nothing yet, not even that it is loading.
  await expect(page.locator("#main").locator("h1, strong, [data-state]").first()).toBeAttached();
  await page.waitForLoadState("domcontentloaded");
}

const hrefs = (page: Page, among: string) => page.locator(`${among} a[href], a${among}[href]`).evaluateAll((all) => all.map((a) => (a as HTMLAnchorElement).pathname));

/** Where someone gets from a page, also from its closed parts and its menus. */
async function linksOn(page: Page): Promise<string[]> {
  await page.evaluate(() => {
    for (const d of document.querySelectorAll<HTMLDetailsElement>("#main details")) d.open = true;
  });
  await expect(page.locator('#main [data-state="loading"]')).toHaveCount(0);
  const found = await page.locator("a[href]").evaluateAll((all) => all.map((a) => (a as HTMLAnchorElement).pathname));
  const menus = page.locator("#main :is([aria-haspopup=menu], [aria-haspopup=true]):not(:disabled, [inert] *)").filter({ visible: true });
  // The first ones: a long list has the same menu in each row.
  for (const menu of (await menus.all()).slice(0, 6)) {
    await menu.click({ timeout: 2_000 }).catch(() => undefined);
    found.push(...(await hrefs(page, "[role^=menu]")));
    await page.keyboard.press("Escape");
  }
  return found;
}

/** Follows every link there is, from the first page and from `doors`. The first check does this, and the others wait for it. */
export async function crawl(page: Page, doors: string[] = []): Promise<void> {
  test.setTimeout(1_200_000);
  await signIn(page);
  const waiting = ["", ...doors];
  const known = new Set(waiting);
  const alike = new Map<string, number>();
  const out: View[] = [];
  const from = new Map<string, string>();
  const nowhere: string[] = [];
  for (let path = waiting.shift(); path !== undefined; path = waiting.shift()) {
    const reads = new Set<string>();
    const listen = (r: Request) => {
      const op = new RegExp(`/api/v1/${org}/([a-z_]+\\.[a-z_]+)$`).exec(new URL(r.url()).pathname)?.[1];
      if (op && op !== "access.me") reads.add(op);
    };
    page.on("request", listen);
    await open(page, path);
    const there = await settle(page).then(() => true, () => false);
    page.off("request", listen);
    if (!there) {
      nowhere.push(`${path}, from a link on ${from.get(path) || "the first page"}: ${await page.locator("#main").innerText()}`);
      continue;
    }
    if (path) out.push({ path, reads: [...reads] });
    const links = await linksOn(page);
    for (const link of links) {
      const next = link.startsWith(`/${org}/`) ? link.slice(org.length + 2) : "";
      const cut = next.lastIndexOf("/") + 1;
      // Objects are counted apart from the lists beside them: `pulls/12` is not like `pulls/open`.
      const what = kind(next);
      const parent = what ? "" : next.slice(0, cut) + (cut > 0 && /\d/.test(next.slice(cut)) ? "1" : "");
      const n = alike.get(parent) ?? 0;
      const like = alikeAs(next);
      const same = alike.get(like) ?? 0;
      if (!next || next.startsWith("send/") || known.has(next) || (parent && n >= ALIKE) || same >= ALIKE) continue;
      known.add(next);
      from.set(next, path);
      alike.set(parent, n + 1);
      alike.set(like, same + 1);
      waiting.push(next);
    }
  }
  expect(out.length, "the crawl found the areas").toBeGreaterThan(3);
  expect(out.filter((v) => v.reads.length > 0).length, "the crawl saw what views read").toBeGreaterThan(3);
  writeFileSync(kept, JSON.stringify(out));
  // The others can still be checked, so all that lead nowhere are said at once.
  expect.soft(nowhere, "links that lead nowhere").toEqual([]);
  const reached = new Set(out.map((v) => kind(v.path)));
  expect(kinds.map((k) => k.name).filter((k) => !reached.has(k)), "a page that nothing leads to").toEqual([]);
}

export async function fits(page: Page, where: string): Promise<void> {
  const wide = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
  // What sticks out, so that nobody has to look for it.
  const what = wide <= 0 ? "" : await page.evaluate(() => {
    const edge = document.documentElement.clientWidth;
    // What is in a part that scrolls or cuts by itself does not widen the page.
    const held = (x: Element): boolean => x.parentElement !== null && x.parentElement !== document.body && (getComputedStyle(x.parentElement).overflowX !== "visible" || held(x.parentElement));
    const over = (x: Element) => x.getBoundingClientRect().right > edge + 1 && !held(x);
    const out = [...document.querySelectorAll("body *")].filter((x) => over(x) && ![...x.children].some(over));
    return out.slice(0, 3).map((x) => `${x.tagName.toLowerCase()}.${x.className} "${x.textContent?.slice(0, 40)}"`).join(", ");
  });
  expect.soft(wide, `${where} scrolls sideways: ${what}`).toBeLessThanOrEqual(0);
}
