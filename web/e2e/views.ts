// Finding every view there is, by following links as a person would.
import { readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { Page, Request } from "@playwright/test";
import { expect, test } from "./film";
import { open, org, signIn } from "./product";

/** At most this many pages of one shape, such as `tickets/t/…`, because the rest are alike. */
const ALIKE = 4;
/** What pages have in common that show the same thing about different parents: `code/…/files` and the kind of file. */
export const shape = (path: string): string => {
  const [area, , what] = path.split("/");
  return what ? `${area}/*/${what} ${/\.\w+$/.exec(path)?.[0] ?? ""}` : path;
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

export async function settle(page: Page): Promise<void> {
  // Every view has one, and an address that leads on to another shows nothing for a moment.
  await expect(page.locator("#main h1").first()).toBeVisible();
  await expect(page.locator('#main [data-state="loading"]')).toHaveCount(0);
  // An editor shows what the server thinks of a draft a moment later.
  await expect(page.locator('#main [role="group"][aria-busy="true"]')).toHaveCount(0);
  // A page whose code is still on its way shows nothing yet, not even that it is loading.
  await expect(page.locator("#main").locator("h1, strong, [data-state]").first()).toBeAttached();
  await page.waitForLoadState("domcontentloaded");
}

/** Follows every link there is. The first check does this, and the others wait for it. */
export async function crawl(page: Page): Promise<void> {
  test.setTimeout(600_000);
  await signIn(page);
  const waiting = [""];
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
    const links = await page.locator("a[href]").evaluateAll((all) => all.map((a) => (a as HTMLAnchorElement).pathname));
    for (const link of links) {
      const next = link.startsWith(`/${org}/`) ? link.slice(org.length + 2) : "";
      const cut = next.lastIndexOf("/") + 1;
      // Objects are counted apart from the lists beside them: `pulls/12` is not like `pulls/open`.
      const parent = next.slice(0, cut) + (cut > 0 && /\d/.test(next.slice(cut)) ? "1" : "");
      const n = alike.get(parent) ?? 0;
      const same = alike.get(shape(next)) ?? 0;
      if (!next || known.has(next) || (parent && n >= ALIKE) || same >= ALIKE) continue;
      known.add(next);
      from.set(next, path);
      alike.set(parent, n + 1);
      alike.set(shape(next), same + 1);
      waiting.push(next);
    }
  }
  expect(out.length, "the crawl found the areas").toBeGreaterThan(3);
  expect(out.filter((v) => v.reads.length > 0).length, "the crawl saw what views read").toBeGreaterThan(3);
  writeFileSync(kept, JSON.stringify(out));
  // The others can still be checked, so all that lead nowhere are said at once.
  expect(nowhere, "links that lead nowhere").toEqual([]);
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
