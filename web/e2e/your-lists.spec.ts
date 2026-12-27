import { expect, test } from "./film";
import { Agent, asSam, open, org, signIn } from "./product";

test("a list is read to its end, and not only its first page", async ({ page, request }) => {
  const boss = Agent.owner(request);
  for (const [name, handle] of [["Aspen", "aspen"], ["Zelkova", "zelkova"]]) await boss.use("access_create_team", { name, handle, visibility: "organization" }).catch(() => undefined);
  const all: { name: string }[] = [];
  for (let after: string | undefined; ; ) {
    // Not as a tool, because agents get long answers in short.
    const some = (await asSam(request, "access_teams", after ? { after } : {})).output as { items: { name: string }[]; next?: string | null };
    all.push(...some.items);
    if (!some.next) break;
    after = some.next;
  }
  expect(all.map((team) => team.name)).toContain("Zelkova");
  // The server gives a hundred at a time. Here it is a third of them, so that nobody has to create hundreds.
  const some = Math.ceil(all.length / 3);
  await page.route(`**/api/v1/${org}/access.teams`, async (route) => {
    const at = Number(route.request().postDataJSON().after ?? 0);
    const answer = await (await route.fetch({ postData: "{}" })).json();
    const next = at + some < all.length ? String(at + some) : null;
    await route.fulfill({ json: { ...answer, current: null, output: { items: all.slice(at, at + some), next } } });
  });
  await signIn(page);
  await open(page, "workflows/new");
  await page.getByRole("button", { name: /^Belongs to/ }).click();
  for (const team of all) await expect(page.getByRole("menuitem", { name: team.name, exact: true })).not.toHaveCount(0);
  await page.getByRole("menuitem", { name: "Zelkova" }).click();
  await expect(page.getByText("Belongs to Zelkova")).toBeVisible();
});

test("the command menu finds what is on no first page", async ({ page, request }) => {
  // What is written is found within a minute.
  test.setTimeout(90_000);
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Aspen", handle: "aspen" }).catch(() => undefined);
  const ticket = await boss.use("tickets_create", { team: "aspen", title: "Oil the weathercock" });
  await signIn(page);
  // As if thousands of tickets were newer than this one.
  await page.route(`**/api/v1/${org}/tickets.list`, async (route) => {
    const answer = await (await route.fetch()).json();
    await route.fulfill({ json: { ...answer, output: { ...answer.output, items: [] } } });
  });
  await open(page, "");
  await expect(async () => expect((await boss.use("search_find", { text: "weathercock" })).items).toHaveLength(1)).toPass({ timeout: 60_000 });
  await page.locator("#main h1").first().waitFor();
  await page.keyboard.press("Control+k");
  await page.getByRole("combobox", { name: "Find, do or ask" }).fill("weathercock");
  await page.getByRole("option", { name: /^Oil the weathercock/ }).click();
  await expect(page).toHaveURL(new RegExp(`/tickets/t/${ticket.id}$`));
  // Teams are found too, by reading all of them.
  await page.keyboard.press("Control+k");
  await page.getByRole("combobox", { name: "Find, do or ask" }).fill("aspen");
  await page.getByRole("option", { name: "Aspen", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Aspen", exact: true })).toBeVisible();
});

test("names come at once in a large organization, and anyone in it is found", async ({ page, request }) => {
  const boss = Agent.owner(request);
  const real = (await boss.use("access_members", { limit: 10_000 })).items as { id: string; name: string }[];
  // Before everyone who is really here, so that they are not among the first 200.
  const many = Array.from({ length: 300 }, (_, n) => ({ ...real[0], id: `0000000${String(n).padStart(5, "0")}`, name: `Stranger ${n}` }));
  const asked: unknown[] = [];
  await page.route(`**/api/v1/${org}/access.members`, (route) => {
    const input = route.request().postDataJSON() as { after?: string; limit?: number };
    asked.push(input);
    const all = [...many, ...real];
    const from = Number(input.after ?? 0);
    const to = from + (input.limit ?? 200);
    return route.fulfill({ json: { seq: 1, events: [], repeated: false, current: null, output: { items: all.slice(from, to), next: to < all.length ? String(to) : null } } });
  });
  await signIn(page);
  await open(page, "members");
  await expect(page.getByRole("link", { name: "Stranger 299" })).toBeVisible();
  const { name } = real.at(-1) as { name: string };
  await page.keyboard.press("ControlOrMeta+k");
  await page.getByRole("combobox", { name: "Find, do or ask" }).fill(name);
  await expect(page.getByRole("option", { name, exact: true }).first()).toBeVisible();
  // One question for all of them, on every screen. A second kind would be a second list of everyone.
  expect(new Set(asked.map((a) => JSON.stringify(a)))).toEqual(new Set(['{"limit":10000}']));
});

test("a screen whose code is here is shown without a waiting state", async ({ page }) => {
  await signIn(page);
  // Who someone is takes longer than the code of the screen, as it does over most connections.
  await page.route(`**/api/v1/${org}/access.me`, async (route) => {
    await new Promise((r) => setTimeout(r, 500));
    await route.fallback();
  });
  // Every waiting state in the place of a whole screen, however short. React would keep it for 300 ms.
  await page.addInitScript(() => {
    const seen: string[] = [];
    Object.assign(window, { seen });
    const look = () => {
      if (document.querySelector("#main > .waiting")) seen.push(location.pathname);
    };
    new MutationObserver(look).observe(document, { childList: true, subtree: true });
  });
  // These show their frame while their content is on its way, so only code can be waited for in its place.
  for (const place of ["chat", "members"]) {
    await open(page, place);
    await expect(page.locator("main h1").first()).toBeVisible();
    expect(await page.evaluate(() => (window as unknown as { seen: string[] }).seen)).toEqual([]);
  }
  // Pointing at a link is enough for the code behind it to come.
  const code = page.waitForResponse(/assets\/Agents-.*\.js/);
  await page.getByRole("navigation", { name: "Main screens" }).first().getByRole("link", { name: "Agents" }).hover();
  await code;
});

test("the audit log and a team's tickets are read back to their beginning, and stay on screen meanwhile", async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Rowan", handle: "rowan", visibility: "organization" });
  const made = ["Air the loft", "Beat the rugs", "Clean the flue", "Dust the rafters", "Empty the bins", "Fix the latch", "Grease the hinge"];
  for (const title of made) await boss.use("tickets_create", { team: "rowan", title });
  await signIn(page);
  // As if the page were busy all the time. The browser then says in one go that something was out of sight, and that it has come into sight.
  await page.addInitScript(() => {
    const Real = window.IntersectionObserver;
    window.IntersectionObserver = class extends Real {
      constructor(said: IntersectionObserverCallback, how?: IntersectionObserverInit) {
        super((seen, me) => said([...seen.map((e) => ({ boundingClientRect: e.boundingClientRect, target: e.target, isIntersecting: !e.isIntersecting }) as IntersectionObserverEntry), ...seen], me), how);
      }
    };
  });
  // As if there were many times as much: the server gives a small part at a time, whatever the page asks for.
  let part = 0;
  for (const op of ["access.audit", "tickets.list"])
    await page.route(`**/api/v1/${org}/${op}`, (route) => route.continue({ postData: JSON.stringify({ ...route.request().postDataJSON(), limit: part }) }));
  /** Goes to the end, and says how often the list was taken off the screen on the way. */
  const toTheEnd = async (list: string) => {
    await expect(page.locator(list).first()).toBeVisible();
    await page.evaluate((list) => {
      new MutationObserver(() => {
        if (!document.querySelector(list)) document.body.dataset.gone = "yes";
      }).observe(document.body, { childList: true, subtree: true });
    }, list);
    // Each part takes a scroll, and the audit log of all scripts together has about 20 of them.
    await expect(async () => {
      await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight));
      await expect(page.getByRole("button", { name: "Show more" })).toHaveCount(0, { timeout: 200 });
    }).toPass({ timeout: 20_000, intervals: [100] });
    expect(await page.evaluate(() => document.body.dataset.gone)).toBeUndefined();
  };

  const whole: number[] = [];
  for (let before: number | undefined; ; ) {
    // Not as a tool, because agents get long answers in short.
    const some = (await asSam(request, "access_audit", { limit: 1000, ...(before ? { before } : {}) })).output as { entries: { seq: number }[]; next?: number | null };
    whole.push(...some.entries.map((e) => e.seq));
    if (!some.next) break;
    before = some.next;
  }
  part = Math.ceil(whole.length / 5);
  await open(page, "organization/audit");
  await toTheEnd("#main .audit");
  await expect(page.locator("#main .audit > li")).toHaveCount(whole.length);
  // Something new comes on top, and the rest stays.
  await boss.use("access_create_team", { name: "Rowan too", handle: "rowan-too", visibility: "organization" });
  await expect(page.locator("#main .audit > li")).toHaveCount(whole.length + 1);

  part = 3;
  await open(page, "tickets/rowan/open");
  await toTheEnd("#main .row");
  for (const title of made) await expect(page.getByRole("link", { name: title }).first()).toBeVisible();
});
