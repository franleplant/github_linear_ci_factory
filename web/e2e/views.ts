// Finding every view there is, by following links as a person would. `map.spec.ts` does it once,
// and the checks of every view read what it found.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import type { Page, Request } from "@playwright/test";
import { expect } from "./film";
import { open, org, signIn } from "./product";

/**
 * `kind` is the same for views that differ only in what they are about: they read the same.
 * `own` are the reads that are not made for the frame around every view, or for names.
 */
export type View = { path: string; reads: string[]; own: string[]; kind: string };

/** At most this many pages of one kind, because the rest are alike. */
const ALIKE = 4;
/** Reads for the names and pictures of members, on whatever view mentions one. */
const NAMES = ["access.members", "access.picture", "access.pictures"];
const FOUND = "../evidence-out/views.json";

export async function settle(page: Page): Promise<void> {
  // Every view has one, and an address that leads on to another shows nothing for a moment.
  await expect(page.locator("#main h1").first()).toBeVisible();
  await expect(page.locator('#main [data-state="loading"]')).toHaveCount(0);
  await page.waitForLoadState("domcontentloaded");
}

/** Signs in, and gives every view there is, with up to `each` of one kind. */
export async function views(page: Page, each = 2): Promise<View[]> {
  await signIn(page);
  const count = new Map<string, number>();
  return (JSON.parse(readFileSync(FOUND, "utf8")) as View[]).filter(({ kind }) => {
    count.set(kind, (count.get(kind) ?? 0) + 1);
    return (count.get(kind) ?? 0) <= each;
  });
}

export async function findViews(page: Page): Promise<View[]> {
  await signIn(page);
  const waiting = [""];
  const known = new Set(waiting);
  const under = new Map<string, number>();
  const alike = new Map<string, number>();
  const out: Omit<View, "kind" | "own">[] = [];
  const at = new Set<string>();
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
    // Permanent addresses lead on to the view that has its own.
    const address = new URL(page.url()).pathname;
    if (at.has(address)) continue;
    at.add(address);
    const kind = `${path.split("/").length}: ${[...reads].sort().join(" ")}`;
    const n = (alike.get(kind) ?? 0) + 1;
    alike.set(kind, n);
    // The links of one more that is alike lead to more that are alike.
    if (n > ALIKE) continue;
    out.push({ path: address.slice(org.length + 2), reads: [...reads] });
    const links = await page.locator("a[href]").evaluateAll((all) => all.map((a) => (a as HTMLAnchorElement).pathname));
    for (const link of links) {
      const next = link.startsWith(`/${org}/`) ? link.slice(org.length + 2) : "";
      const parent = next.slice(0, next.lastIndexOf("/") + 1);
      const n = under.get(parent) ?? 0;
      if (!next || known.has(next) || (parent && n >= 2 * ALIKE)) continue;
      known.add(next);
      under.set(parent, n + 1);
      waiting.push(next);
    }
  }
  const common = (op: string): boolean => out.filter((v) => v.reads.includes(op)).length > out.length / 2 || NAMES.includes(op);
  const all = out.map((v): View => {
    const own = v.reads.filter((op) => !common(op)).sort();
    const place = v.path.split("/");
    return { ...v, own, kind: `${place[0]}/${place.length}: ${own.join(" ")}` };
  });
  expect(out.length, "the crawl found the areas").toBeGreaterThan(3);
  mkdirSync("../evidence-out", { recursive: true });
  writeFileSync(FOUND, JSON.stringify(all, null, 2));
  return all;
}

export async function fits(page: Page, where: string): Promise<void> {
  const wide = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
  expect.soft(wide, `${where} scrolls sideways`).toBeLessThanOrEqual(0);
}
