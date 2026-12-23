// Finding every view there is, by following links as a person would.
import type { Page, Request } from "@playwright/test";
import { expect } from "./film";
import { open, org, signIn } from "./product";

/** At most this many pages of one shape, such as `tickets/t/…`, because the rest are alike. */
const ALIKE = 4;
export type View = { path: string; reads: string[] };
let found: View[] | undefined;

export async function settle(page: Page): Promise<void> {
  // Every view has one, and an address that leads on to another shows nothing for a moment.
  await expect(page.locator("#main h1").first()).toBeVisible();
  await expect(page.locator('#main [data-state="loading"]')).toHaveCount(0);
  await page.waitForLoadState("domcontentloaded");
}

export async function views(page: Page): Promise<View[]> {
  await signIn(page);
  if (found) return found;
  const waiting = [""];
  const known = new Set(waiting);
  const alike = new Map<string, number>();
  const out: View[] = [];
  for (let path = waiting.shift(); path !== undefined; path = waiting.shift()) {
    const reads = new Set<string>();
    const listen = (r: Request) => {
      const op = new RegExp(`/api/${org}/([a-z_]+\\.[a-z_]+)$`).exec(new URL(r.url()).pathname)?.[1];
      if (op && op !== "access.me") reads.add(op);
    };
    page.on("request", listen);
    await open(page, path);
    await settle(page);
    page.off("request", listen);
    if (path) out.push({ path, reads: [...reads] });
    const links = await page.locator("a[href]").evaluateAll((all) => all.map((a) => (a as HTMLAnchorElement).pathname));
    for (const link of links) {
      const next = link.startsWith(`/${org}/`) ? link.slice(org.length + 2) : "";
      const parent = next.slice(0, next.lastIndexOf("/") + 1);
      const n = alike.get(parent) ?? 0;
      if (!next || known.has(next) || (parent && n >= ALIKE)) continue;
      known.add(next);
      alike.set(parent, n + 1);
      waiting.push(next);
    }
  }
  expect(out.length, "the crawl found the areas").toBeGreaterThan(3);
  found = out;
  return out;
}

/** Does the same with every view, some of them side by side, each in a tab of its own. */
export async function eachView(page: Page, all: View[], what: (tab: Page, view: View) => Promise<void>, tabs = 3): Promise<void> {
  const waiting = [...all];
  const one = async (tab: Page) => {
    for (let view = waiting.shift(); view; view = waiting.shift()) await what(tab, view);
  };
  const others = await Promise.all(Array.from({ length: tabs - 1 }, () => page.context().newPage()));
  await Promise.all([page, ...others].map(one));
  for (const tab of others) await tab.close();
}

export async function fits(page: Page, where: string): Promise<void> {
  const wide = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
  expect.soft(wide, `${where} scrolls sideways`).toBeLessThanOrEqual(0);
}
