// Finding every view there is, by following links as a person would.
import type { Page, Request } from "@playwright/test";
import { expect } from "./film";
import { open, org, signIn } from "./product";

/** At most this many pages of one shape, such as `tickets/t/…`, because the rest are alike. */
const ALIKE = 4;
/** What pages have in common that show the same thing about different parents: `code/…/files` and the kind of file. */
export const shape = (path: string): string => {
  const [area, , what] = path.split("/");
  return what ? `${area}/*/${what} ${/\.\w+$/.exec(path)?.[0] ?? ""}` : path;
};
let found: { path: string; reads: string[] }[] | undefined;

export async function settle(page: Page): Promise<void> {
  // Every view has one, and an address that leads on to another shows nothing for a moment.
  await expect(page.locator("#main h1").first()).toBeVisible();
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
      const same = alike.get(shape(next)) ?? 0;
      if (!next || known.has(next) || (parent && n >= ALIKE) || same >= ALIKE) continue;
      known.add(next);
      alike.set(parent, n + 1);
      alike.set(shape(next), same + 1);
      waiting.push(next);
    }
  }
  expect(out.length, "the crawl found the areas").toBeGreaterThan(3);
  found = out;
  return out;
}

export async function fits(page: Page, where: string): Promise<void> {
  const wide = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
  // What sticks out, so that nobody has to look for it.
  const what = wide <= 0 ? "" : await page.evaluate(() => {
    const edge = document.documentElement.clientWidth;
    const out = [...document.querySelectorAll("#main *")].filter((x) => x.getBoundingClientRect().right > edge + 1 && ![...x.children].some((c) => c.getBoundingClientRect().right > edge + 1));
    return out.slice(0, 3).map((x) => `${x.tagName.toLowerCase()}.${x.className} "${x.textContent?.slice(0, 40)}"`).join(", ");
  });
  expect.soft(wide, `${where} scrolls sideways: ${what}`).toBeLessThanOrEqual(0);
}
