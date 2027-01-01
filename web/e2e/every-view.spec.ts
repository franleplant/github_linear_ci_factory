// Checks every view there is, found by following links as a person would, so an area that is
// added later is checked without anyone remembering to (QUAL-6 to QUAL-9, QUAL-12).
//
// Runs after the recordings, which leave real content behind.
import AxeBuilder from "@axe-core/playwright";
import type { Page } from "@playwright/test";
import { expect, test } from "./film";
import { Agent, org, signIn, signInToEmpty } from "./product";
import { Keys, signUp } from "./person";
import { explain, menuReads, pause, fits, settle, shape, views, visit } from "./views";

async function accessible(page: Page, where: string): Promise<void> {
  const tags = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"];
  // The bars at the edge of the screen cover a part of whatever is behind them until someone scrolls. That says
  // nothing about how large it is, so for this they stand where the page ends.
  const still = await page.addStyleTag({ content: ".page > .dock, .bar { position: static !important; }" });
  const { violations } = await new AxeBuilder({ page }).withTags(tags).analyze();
  await still.evaluate((e) => (e as Element).remove());
  const said = violations.map((v) => `${v.id}: ${v.help}\n    ${v.nodes.map((n) => `${n.target.join(" ")} ${n.failureSummary?.split("\n")[1]?.trim() ?? ""}`).join("\n    ")}`);
  expect.soft(said, where).toEqual([]);
}
const prefer = (page: Page, prefs: object) => page.addInitScript((p) => localStorage.setItem("prefs", JSON.stringify(p)), prefs);

test.describe.configure({ mode: "parallel", timeout: 300_000 });
test.use({ full: false, video: "off", contextOptions: { reducedMotion: "reduce" } });

test("every view meets WCAG 2.2 AA as far as a program can tell, light and dark", async ({ page }) => {
  for (const { path } of await views(page)) {
    await visit(page, path);
    await settle(page);
    for (const colorScheme of ["light", "dark"] as const) {
      await page.emulateMedia({ colorScheme });
      await accessible(page, `${path}, ${colorScheme}`);
    }
    // Whoever asked their computer for less motion gets none that moves things.
    const moving = await page.evaluate(() =>
      document.getAnimations().flatMap((a) => {
        const moves = a.effect instanceof KeyframeEffect && a.effect.getKeyframes().some((k) => ["transform", "translate", "scale", "rotate", "left", "top", "width", "height"].some((x) => x in k));
        return a.playState === "running" && moves ? [`${(a.effect as KeyframeEffect).target?.className} ${(a as CSSAnimation).animationName ?? ""}`] : [];
      }),
    );
    expect.soft(moving, `${path} moves`).toEqual([]);
  }
});

test("every view fits a phone and the narrowest screen, with room for fingers", async ({ browser, page }) => {
  const all = await views(page);
  const phone = await browser.newContext({ viewport: { width: 390, height: 800 }, hasTouch: true, isMobile: true, reducedMotion: "reduce" });
  const small = await phone.newPage();
  await signIn(small);
  for (const { path } of all) {
    await small.setViewportSize({ width: 390, height: 800 });
    await visit(small, path);
    await settle(small);
    await accessible(small, `${path}, phone`);
    await fits(small, `${path} at 390`);
    // WCAG 1.4.10: what someone sees who enlarges a 1280 pixel wide window four times.
    await small.setViewportSize({ width: 320, height: 640 });
    await fits(small, `${path} at 320`);
  }
  await phone.close();
});

/** What someone can press or fill in here, by name, also behind the buttons that open a menu. */
async function offers(page: Page): Promise<Set<string>> {
  // What can be unfolded, and what a list only fetches when someone gets to its end.
  const unfold = () =>
    page.evaluate(() => {
      const closed = document.querySelectorAll<HTMLDetailsElement>("#main details:not([open])");
      for (const d of closed) d.open = true;
      return closed.length;
    });
  await unfold();
  // Activity and the audit log have no end, and each stretch asks for hundreds of things. What they offer is there at the start.
  const rounds = (await page.locator("#main :is(.told, .audit)").count()) > 0 ? 1 : 20;
  for (let last = 0, i = 0; i < rounds; i++) {
    await pause(page);
    // Step by step, because some rows only ask for what they show once they are in sight. Only as far as the
    // page went when the round began, because a long list grows as fast as one scrolls.
    const tall = await page.evaluate(async (from) => {
      const end = document.body.scrollHeight;
      for (let y = Math.max(0, from - window.innerHeight); y < end; y += window.innerHeight) {
        window.scrollTo(0, y);
        await new Promise((seen) => requestAnimationFrame(() => setTimeout(seen, 20)));
      }
      window.scrollTo(0, document.body.scrollHeight);
      return end;
    }, last);
    await page.waitForTimeout(150);
    const more = page.locator('#main button[aria-busy="true"], #main [data-state="loading"]');
    // All checks here ask as one person, and together sometimes for more than one may, so a page waits its turn.
    await expect(more).toHaveCount(0, { timeout: 60_000 });
    // On a busy machine a line can pass before the page notices that it was in sight. Someone who reads stays longer.
    const later = () =>
      page.evaluate(() => {
        const all = [...document.querySelectorAll('#main [data-state="later"]')].filter((e) => e.checkVisibility());
        all[0]?.scrollIntoView({ block: "center" });
        return all.length;
      });
    await expect.poll(later, { intervals: [50], timeout: 60_000 }).toBe(0);
    await expect(more).toHaveCount(0, { timeout: 60_000 });
    // What only came once it was in sight can have closed parts of its own.
    if ((await unfold()) === 0 && tall === last) break;
    last = tall;
  }
  // What did not load offers less, which says nothing about the size of the screen.
  await expect(page.locator('#main [data-state="error"], #main [data-state="offline"]')).toHaveCount(0);
  const names = (among: string) =>
    page.locator(among).evaluateAll((all) =>
      all.flatMap((e) => {
        // A button that opens a menu is not an offer by itself. What is in the menu is. Nor is a list of one
        // file beside that file. Activity and the audit log have no end, and how far each screen got says nothing about them.
        if (!e.checkVisibility() || e.closest("[inert]") || e.closest(".change-list:not(:has(li ~ li))") || e.matches(":is(.told, .audit) :is(a, button, summary)") || e.matches("[aria-haspopup=menu], [aria-haspopup=true], .tabs-rare > button")) return [];
        const label = (e as HTMLInputElement).labels?.[0]?.innerText;
        // Without the key that does the same, which is only shown to those who have a keyboard.
        const keys = [...e.querySelectorAll<HTMLElement>("kbd, .keys")].map((k) => k.innerText);
        const text = keys.reduce((t, k) => (t.trim().endsWith(k) ? t.trim().slice(0, -k.length) : t), (e as HTMLElement).innerText);
        const name = e.getAttribute("aria-label") || label || text || e.getAttribute("title") || "";
        // A count at the end, or how long ago it was, may have changed since the other screen was read, and so may what is new.
        const still = name
          .replaceAll(/\s+/g, " ")
          .replaceAll(/\b(\d+ \w+ ago|\d+ ?(sec|min|[smhdw])|now|yesterday)\b/gi, "")
          .replace(/( \d+)? \d+ new messages?$/, "")
          // It says how many were in sight for a while, and this looks at each screen only in passing.
          .replace(/^((Approve|Merge) (this|these) \d+|Approve \d+ and merge \d+)$/, "Approve those you have seen");
        return still.trim() ? [still.trim().replaceAll(/ +/g, " ").replace(/ \d+$/, "")] : [];
      }),
    );
  const all = await names(["a[href]", "button", "input", "select", "textarea", "summary"].map((x) => `#main ${x}`).join());
  const menus = page.locator("#main :is([aria-haspopup=menu], [aria-haspopup=true]):not(:disabled, [inert] *)");
  // The rows of one list have menus alike, and a list can have hundreds of rows. The first ones stand for the rest.
  const few = await menus.evaluateAll((every, most) => {
    const opened = new Map<Element, number>();
    return every.flatMap((menu, i) => {
      const list = menu.closest("ul, ol, table, [role=list]");
      // Nor do those in activity and the audit log count, for the same reason as above.
      if (!menu.checkVisibility() || menu.closest(".told, .audit")) return [];
      if (list) opened.set(list, (opened.get(list) ?? 0) + 1);
      return list && (opened.get(list) ?? 0) > most ? [] : [i];
    });
  }, 10);
  for (const i of few) {
    const menu = menus.nth(i);
    await menu.click({ timeout: 5_000 });
    await expect(page.getByRole("menu").first()).toBeVisible();
    all.push(...(await names("[role^=menuitem]")));
    await page.keyboard.press("Escape");
    await expect(page.getByRole("menu")).toHaveCount(0);
  }
  return new Set(all);
}

test("everything that a view offers on a wide screen, it offers on a phone", async ({ browser, page }) => {
  const all = await views(page, 10_000);
  const phone = await browser.newContext({ viewport: { width: 390, height: 800 }, hasTouch: true, isMobile: true, reducedMotion: "reduce" });
  const small = await phone.newPage();
  await signIn(small);
  // Twice a page stopped answering that opens in half a second, the second time the wide one, and nobody knows why.
  for (const p of [page, small]) await explain(p);
  const seen = new Set<string>();
  // Where a wide screen has a list and what is chosen in it side by side, a phone has them on two pages. A
  // decision on the first page is one of those in chat.
  const besides = (path: string) => (/^(home|chat)\b/.test(path) ? "beside" : path);
  // Two versions beside each other cannot be read on half a phone, so it shows one above the other.
  // A phone goes back from a thread instead of closing it, and what leads to the newest message is there
  // only while that is out of sight.
  const apart = ["Side by side", "Close", "Newest"];
  // What a wide screen of the chat has beside this page, and a phone on a page of its own.
  const beside = (path: string) => (path === "chat" ? "chat/unread" : /^(chat\/c\/\w+)\/t\//.exec(path)?.[1]);
  const wide = new Map<string, Map<string, string>>();
  const there = new Map<string, Set<string>>();
  for (const { path } of all) {
    // Pages of one shape offer the same.
    if (seen.has(shape(path))) continue;
    seen.add(shape(path));
    for (const p of [page, small]) {
      await visit(p, path);
      await settle(p);
    }
    // Some addresses lead on, such as from an object to its place in the chat.
    const at = new URL(page.url()).pathname.slice(org.length + 2);
    const where = besides(at);
    const onPhone = await offers(small);
    if (path === "home") {
      await small.locator("#main .home-row a").first().tap();
      await settle(small);
      for (const x of await offers(small)) onPhone.add(x);
    }
    const other = beside(at);
    if (other) {
      await visit(small, other);
      await settle(small);
      for (const x of await offers(small)) onPhone.add(x);
    }
    there.set(where, new Set([...(there.get(where) ?? []), ...onPhone]));
    wide.set(where, new Map([...(wide.get(where) ?? []), ...[...(await offers(page))].map((x) => [x, path] as const)]));
  }
  for (const [where, offered] of wide) {
    const missing = [...offered].filter(([x]) => !there.get(where)?.has(x) && !apart.includes(x)).map(([x, path]) => `${x} (${path})`);
    expect.soft(missing, where).toEqual([]);
  }
  await phone.close();
});

test("a closed part says what it holds, and hides nothing that warns", async ({ page }) => {
  for (const { path } of await views(page)) {
    await visit(page, path);
    await settle(page);
    const wrong = await page.evaluate(() => {
      const seen = (e: Element) => e.checkVisibility();
      return [...document.querySelectorAll<HTMLDetailsElement>("#main details:not([open])")].filter(seen).flatMap((d) => {
        const summary = d.querySelector("summary")?.innerText.trim() ?? "";
        const vague = !/\p{L}/u.test(summary) || /^(more|details|show|show more|other|advanced)$/i.test(summary) ? [`says only "${summary}"`] : [];
        // What went wrong or stops work, unless the same words are in plain view.
        const inView = [...document.querySelectorAll('#main :is([data-tone="bad"], [role="alert"])')].filter(seen).map((e) => e.textContent?.trim());
        // It can say so itself, such as "12 other results, 1 failed", or with the sign that shared parts put there.
        if ([...d.querySelectorAll('summary :is([data-tone="bad"], .warns)')].some(seen)) return vague;
        const hidden = [...d.querySelectorAll('[data-tone="bad"], [role="alert"]')].filter((e) => !seen(e) && !inView.includes(e.textContent?.trim()));
        return [...vague, ...new Set(hidden.map((e) => `"${summary}" hides "${e.textContent?.trim().slice(0, 60)}"`))];
      });
    });
    // Details are closed to begin with, and have the same sign on their button. How something connected is doing is not wrong with this.
    const behind = page.locator("#main .object aside[hidden]").locator('[data-tone="bad"]:not(.connected *), [role="alert"]');
    if ((await behind.count()) > 0) await expect.soft(page.locator(".details-button > .warns"), path).toBeVisible();
    expect.soft(wrong, path).toEqual([]);
  }
});

test("every object has a permanent address, which opens its page, is a link in text, and is found in the menu", async ({ page, request }) => {
  // One of each kind, with its title.
  const kinds = new Map<string, { subject: string; title: string }>();
  await prefer(page, { details: true });
  for (const { path } of await views(page)) {
    await visit(page, path);
    await settle(page);
    const copy = page.locator(".object .columns > aside > .more-of").getByRole("button", { name: /^Copy link/ });
    if ((await copy.count()) === 0) continue;
    const title = await page.locator("#main h1").first().innerText();
    await copy.first().click();
    const address = await page.evaluate(() => navigator.clipboard.readText());
    const kind = /\/at\/([a-z_]+):/.exec(address)?.[1];
    expect(kind, path).toBeDefined();
    if (kind && !kinds.has(kind)) kinds.set(kind, { subject: decodeURIComponent(address.split(/\/at\/|#/)[1] ?? ""), title });
    await page.goto(address);
    await settle(page);
    await expect.soft(page.locator("#main h1").first(), `${address}, copied on ${path}`).toHaveText(title);
  }
  if (process.env.VIEWS) return;
  // Without this, an empty Plumbline would pass.
  for (const kind of ["agent", "claim", "commit", "deployment", "document", "evidence", "member"]) expect([...kinds.keys()]).toContain(kind);
  expect(kinds.size, [...kinds.keys()].join(", ")).toBeGreaterThan(10);

  // Written into text by its name, each becomes a link that says what it is.
  const all = [...kinds.values()];
  const description = all.map((x) => `- see ${x.subject} here`).join("\n");
  const ticket = await Agent.owner(request).use("tickets_create", { team: "core", title: "One of everything", description });
  await visit(page, `at/ticket:${ticket.id}`);
  const lines = page.locator(".said li");
  await expect(lines).toHaveCount(all.length);
  for (const [i, { subject }] of all.entries()) {
    const link = lines.nth(i).locator("a.reference");
    await expect.soft(link, `${subject} in text`).toBeVisible();
    await expect.soft(link, `${subject} in text`).not.toHaveText(subject.slice(subject.indexOf(":") + 1));
  }
  // The menu goes to each by its name.
  for (const { subject, title } of all) {
    await visit(page, "tickets");
    await settle(page);
    await page.keyboard.press("ControlOrMeta+k");
    await page.getByRole("combobox", { name: "Find, do or ask" }).fill(subject, { timeout: 15_000 });
    await page.locator(`.command-menu [data-subject="${subject}"]`).click({ timeout: 15_000 });
    await settle(page);
    await expect.soft(page.locator("#main h1").first(), `${subject} from the menu`).toHaveText(title);
  }
});

test("every view can be used with the keyboard alone, and shows where it is", async ({ page }) => {
  for (const { path } of await views(page)) {
    await visit(page, path);
    await settle(page);
    const wanted = await page.evaluate(() => {
      const all = [...document.querySelectorAll<HTMLElement>("a[href], button, input, select, textarea, summary, [tabindex='0']")];
      // The options of one choice are one stop, the chosen one or else the first, and the arrows go through the others.
      const other = (e: HTMLElement) => {
        if (!(e instanceof HTMLInputElement) || e.type !== "radio" || !e.name) return false;
        const group = all.filter((x): x is HTMLInputElement => x instanceof HTMLInputElement && x.type === "radio" && x.name === e.name && x.form === e.form);
        return e !== (group.find((x) => x.checked) ?? group[0]);
      };
      const seen = all.filter((e) => e.checkVisibility() && !e.matches(":disabled, [tabindex='-1']") && !e.closest("[inert], [aria-hidden=true]") && !other(e));
      seen.forEach((e, i) => {
        e.dataset.stop = String(i);
      });
      // A date has a stop for its day, month, year and calendar.
      return { stops: seen.length, presses: seen.length + 3 * seen.filter((e) => e.matches("[type=date]")).length };
    });
    const reached = new Set<string>();
    // Focus may start in the middle of the page, and what scrolls by itself, such as long code, takes a press too.
    // So go on until all are reached, at most twice around. What came to the page meanwhile, such as the discussion
    // of a run, makes the way longer, up to a limit, because activity has no end.
    let came = 0;
    for (let i = 0; i < 2 * (wanted.presses + Math.min(came, 40)) + 3 && reached.size < wanted.stops; i++) {
      // A terminal needs Tab itself, and says below it which key leads out.
      if (await page.evaluate(() => document.activeElement?.closest(".terminal-screen") != null)) await page.keyboard.press("F6");
      await page.keyboard.press("Tab");
      const at = await page.evaluate(() => {
        const e = document.activeElement as HTMLElement | null;
        if (!e?.dataset.stop) {
          const isNew = e !== null && e !== document.body && !e.dataset.came;
          if (isNew) e.dataset.came = "yes";
          return isNew;
        }
        const marked = (x: Element | null) => {
          const s = x && getComputedStyle(x);
          return Boolean(s && ((s.outlineStyle !== "none" && s.outlineWidth !== "0px") || s.boxShadow.includes("inset")));
        };
        return { stop: e.dataset.stop, marked: marked(e) || marked(e.closest(".row, .composer")), what: e.outerHTML.slice(0, 120) };
      });
      if (at === true) came++;
      if (typeof at === "boolean") continue;
      reached.add(at.stop);
      expect.soft(at.marked, `${path}: focus does not show on ${at.what}`).toBe(true);
    }
    const missed = await page.evaluate((r) => {
      const came = [...document.querySelectorAll<HTMLElement>("#main a[href]:not([data-stop])")];
      // More of a long list comes by itself on the way to its end, so that the button there moves on.
      const movedOn = (e: HTMLElement) => e.innerText === "Show more" && came.some((x) => x.compareDocumentPosition(e) & Node.DOCUMENT_POSITION_FOLLOWING);
      return [...document.querySelectorAll<HTMLElement>("[data-stop]")].filter((e) => !r.includes(e.dataset.stop ?? "") && !movedOn(e)).map((e) => e.outerHTML.slice(0, 120));
    }, [...reached]);
    expect.soft(missed, `${path}: not reached with Tab`).toEqual([]);
  }
});

const refusal = (code: string, status: number) => ({ status, json: { code, message: `Said by the check: ${code}.` } });
const failures = [
  { name: "no access", state: "no-access", answer: refusal("forbidden", 403) },
  { name: "not there", state: "no-access", answer: refusal("not_found", 404) },
  { name: "a defect", state: "error", answer: refusal("broken", 500) },
  { name: "offline", state: "offline", answer: null },
];
// It opens each view many times, so the views are shared out.
const parts = 3;
for (let part = 0; part < parts; part++) {
  test(`every view says so when it is loading, offline, broken or closed to the reader, part ${part + 1}`, async ({ page }) => {
    const defects: string[] = [];
    page.on("pageerror", (e) => defects.push(`${page.url()}: ${e.message}`));
    const seen = new Set<string>();
    const areas = new Set<string>();
    const all = await views(page, 15_000);
    const menu = menuReads();
    for (const { path, reads } of all) {
      // Pages of one shape fail in the same way, so one of each is enough.
      if (seen.has(shape(path))) continue;
      seen.add(shape(path));
      if (seen.size % parts !== part) continue;
      const failing = async (ops: string[], answer: (typeof failures)[number]["answer"] | "never") => {
        await page.unrouteAll({ behavior: "ignoreErrors" });
        await page.route(new RegExp(`/api/v1/${org}/(${ops.join("|").replaceAll(".", "\\.")})$`), async (route) => {
          if (answer === "never") return;
          await (answer ? route.fulfill(answer) : route.abort());
        });
        await visit(page, path);
      };
      // The page More reads nothing itself, nor does a search for nothing, or a guide. What was read there is
      // for the menu, which is on every page.
      if (reads.length === 0 || path === "more" || path === "code/~search" || path.startsWith("help/guide/")) continue;
      await failing(reads, "never");
      await expect.soft(page.locator('#main [data-state="loading"]').first(), `${path} loading`).toBeVisible();
      for (const f of failures) {
        await failing(reads, f.answer);
        await expect.soft(page.locator(`#main [data-state="${f.state}"]`).first(), `${path}, ${f.name}`).toBeVisible();
        await expect.soft(page.getByRole("button", { name: "Try again" }).first(), `${path}, ${f.name}`).toBeVisible();
      }
      // One part failing alone leaves the rest standing. The menu does so as a whole, and its parts on one page of each area.
      const [area = ""] = path.split("/");
      const apart = areas.has(area) ? [...reads.filter((op) => !menu.includes(op)).map((op) => [op]), ...(menu.length > 0 ? [menu] : [])] : reads.map((op) => [op]);
      areas.add(area);
      for (const ops of apart) {
        await failing(ops, failures[2]?.answer ?? null);
        await expect(page.locator("#main")).not.toBeEmpty();
        await page.waitForTimeout(100);
      }
      expect.soft(defects, path).toEqual([]);
    }
    await page.unrouteAll({ behavior: "ignoreErrors" });
  });
}

test("a new organization is told what to do on every view", async ({ page }) => {
  await signInToEmpty(page);
  await page.goto("/empty/more");
  await settle(page);
  const links = await page.locator(".side nav a, .everything a").evaluateAll((all) => all.map((a) => (a as HTMLAnchorElement).pathname));
  for (const path of links) {
    await page.goto(path);
    // There is nothing to show yet, so this leads on to the first steps.
    if (path.endsWith("/home")) await expect(page.getByRole("heading", { name: "First steps" })).toBeVisible();
    await settle(page);
    await accessible(page, `${path}, empty`);
    const notice = page.locator('#main [data-state="empty"]').first();
    // A closed part counts as well, by the line that says what is in it.
    const something = page.locator("#main :is(.row, li, dl, summary):not(nav *)").filter({ visible: true }).first();
    await expect.soft(notice.or(something).first(), `${path} shows something`).toBeVisible();
    if (await notice.isVisible()) await expect.soft(notice.locator("p"), `${path} says what to do`).not.toHaveCount(0);
  }
});

test("no text on any view is left out of translation", async ({ page }) => {
  const all = await views(page);
  await prefer(page, { language: "en-XA" });
  for (const { path } of all) {
    await visit(page, path);
    await settle(page);
    const left = await page.evaluate(() => {
      const out: string[] = [];
      const theirs = "[dir=auto], bdi, .mono, .log-text, .keys, time, pre, code, script, style, option[lang], .avatar";
      const plain = (s: string) => {
        let last = "";
        for (let now = s; now !== last; ) {
          last = now;
          now = now.replace(/⟦[^⟦⟧]*⟧/g, "");
          s = now;
        }
        // Days and dates are written by the browser, which knows each language, but not this made-up one.
        if (/^((Mon|Tue|Wed|Thu|Fri|Sat|Sun)|[A-Z][a-z]{2} \d{1,2}(, \d{4})?)$/.test(s.trim())) return "";
        // Around a link or a time, one text is in several pieces.
        return s.replace(/⟦[^⟦⟧]*$/, "").replace(/^[^⟦⟧]*⟧/, "");
      };
      const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
      for (let n = walk.nextNode(); n; n = walk.nextNode()) {
        const e = n.parentElement;
        if (e && !e.closest(theirs) && e.checkVisibility() && /\p{L}{2}/u.test(plain(n.textContent ?? ""))) out.push(n.textContent ?? "");
      }
      for (const e of document.querySelectorAll("[aria-label], [title], [placeholder]"))
        for (const a of ["aria-label", "title", "placeholder"]) {
          const v = e.getAttribute(a);
          // What a person or a tool wrote, whole, on the short form of it.
          if (a === "title" && e.matches(".mono, [dir=auto]")) continue;
          // React Aria has translations of its own for the button with which a screen reader leaves a dialog.
          if (v === "Dismiss" && e.matches("button[tabindex='-1']")) continue;
          // The whole address of a file whose name is in it.
          if (v && [...e.querySelectorAll(theirs)].some((x) => x.textContent?.startsWith(v.split("/").at(-1) ?? ""))) continue;
          if (v && e.tagName !== "TIME" && /\p{L}{2}/u.test(plain(v))) out.push(`${a}: ${v}`);
        }
      return out;
    });
    expect.soft(left, path).toEqual([]);
  }
});

test("every view works from right to left", async ({ page }) => {
  const all = await views(page);
  await prefer(page, { language: "ar-XB" });
  for (const { path } of all) {
    await visit(page, path);
    await settle(page);
    await expect(page.locator("html")).toHaveAttribute("dir", "rtl");
    await fits(page, `${path} from right to left`);
    const [side, main] = await Promise.all([page.locator(".side").boundingBox(), page.locator("#main").boundingBox()]);
    expect.soft(side?.x, path).toBeGreaterThan(main?.x ?? 0);
  }
  await page.screenshot({ path: "../evidence-out/right-to-left.png" });
});

test("the way in, and a person's own pages, are held to the same", async ({ page }) => {
  await Keys.on(page);
  const check = async (where: string) => {
    for (const colorScheme of ["light", "dark"] as const) {
      await page.emulateMedia({ colorScheme });
      await accessible(page, `${where}, ${colorScheme}`);
    }
    await page.setViewportSize({ width: 320, height: 640 });
    await accessible(page, `${where}, narrow`);
    await fits(page, `${where} at 320`);
    await page.setViewportSize({ width: 1280, height: 800 });
  };
  await page.goto("/account");
  await expect(page.getByRole("heading", { name: "Sign in to Plumbline" })).toBeVisible();
  await check("signing in");
  for (const other of ["Use a password", "Use single sign-on", "Create an account", "I cannot sign in"]) {
    await page.getByRole("button", { name: other }).click();
    await check(other);
    await page.getByRole("button", { name: "Back" }).click();
  }
  await page.goto("/join/acme/nothing#to=vera%40example.com");
  await expect(page.getByLabel("Email address")).toHaveValue("vera@example.com");
  await check("invited");
  await page.goto("/account");
  await signUp(page, "Vera Lind", `vera.${Date.now()}@example.com`);
  for (const path of ["/account", "/account/you", "/account/signing-in", "/account/devices", "/join/acme/nothing"]) {
    await page.goto(path);
    await settle(page);
    await expect(page.locator("#main strong, #main h1").first(), path).toBeVisible();
    await check(path);
  }
  // Of an organization they are not in, they learn nothing but that.
  await visit(page, "tickets");
  await expect(page.getByText("You are not in this organization")).toBeVisible();
  await check("not in the organization");
});
