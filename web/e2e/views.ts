// Finding every view there is, by following links as a person would.
import { readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { Page, Request } from "@playwright/test";
import { expect } from "./film";
import { open, org, signIn } from "./product";

/** At most this many pages of one shape, such as `tickets/t/…`, because the rest are alike. */
const ALIKE = 4;
type View = { path: string; reads: string[] };
/** Each run has an address of its own, so this never holds what another run found. */
const kept = join(tmpdir(), `plumbline-views-${new URL(process.env.E2E_URL ?? "http://none:0").port}.json`);

export async function settle(page: Page): Promise<void> {
  // Every view has one, and an address that leads on to another shows nothing for a moment.
  await expect(page.locator("#main h1").first()).toBeVisible();
  await expect(page.locator('#main [data-state="loading"]')).toHaveCount(0);
  // A page whose code is still on its way shows nothing yet, not even that it is loading.
  await expect(page.locator("#main").locator("h1, strong, [data-state]").first()).toBeAttached();
  await page.waitForLoadState("domcontentloaded");
}

/** Every view, as found once for all checks of them. Leaves the page signed in. */
export async function views(page: Page): Promise<View[]> {
  await signIn(page);
  return JSON.parse(readFileSync(kept, "utf8")) as View[];
}

/** Follows every link there is. The first check does this, and the others wait for it. */
export async function crawl(page: Page): Promise<void> {
  await signIn(page);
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
  writeFileSync(kept, JSON.stringify(out));
}

export async function fits(page: Page, where: string): Promise<void> {
  const wide = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
  expect.soft(wide, `${where} scrolls sideways`).toBeLessThanOrEqual(0);
}
