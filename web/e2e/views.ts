// Finding every view there is, by following links as a person would.
import type { Page, Request } from "@playwright/test";
import { expect } from "./film";
import { open, org, signIn } from "./product";

/** At most this many pages of one shape, such as `tickets/t/…`, because the rest are alike. */
const ALIKE = 4;
let found: { path: string; reads: string[] }[] | undefined;

export async function settle(page: Page): Promise<void> {
  await expect(page.locator("#main")).toBeVisible();
  // A permanent address leads on to the page of what it names. One that stays there names nothing.
  await expect(page).not.toHaveURL(/\/at\//);
  await expect(page.locator("#main")).not.toBeEmpty();
  await expect(page.locator('#main [data-state="loading"]')).toHaveCount(0);
  await page.waitForLoadState("domcontentloaded");
}

export async function views(page: Page): Promise<{ path: string; reads: string[] }[]> {
  await signIn(page);
  if (found) return found;
  const waiting = [""];
  const known = new Set(waiting);
  const alike = new Map<string, number>();
  const out: { path: string; reads: string[] }[] = [];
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

export async function fits(page: Page, where: string): Promise<void> {
  const wide = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
  expect.soft(wide, `${where} scrolls sideways`).toBeLessThanOrEqual(0);
}
