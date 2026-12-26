import { once } from "node:events";
import { readFileSync } from "node:fs";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { Machine } from "./stand-in";
import { Agent, open, org, signIn } from "./product";
import { type Shop, claims, shop } from "./shop";

/** A repository of its own for each script, with a pull request, so that none depends on another. */
async function change(page: Parameters<typeof shop>[0], request: Parameters<typeof shop>[1], name: string) {
  const made = await shop(page, request, name);
  const first = made.shop.push("first", "refund-a-part", "Give back a part of an order");
  const { pull } = await made.shop.ada.use("pulls_create", {
    unsure: {},
    repo: made.shop.repo,
    branch: "refund-a-part",
    title: "Give back a part of an order",
    description: "Customers often return one thing out of several. A clerk can now give back any part of what was paid, more than once, and the receipt says what was kept.",
  });
  const on = `pull:${pull.id}`;
  const ids = await claims(made, on);
  await made.shop.submit("first", first);
  return { ...made, pull: pull.id as number, on, first, ids, path: `evidence/pull/${pull.id}` };
}
async function fix(shop: Shop): Promise<string> {
  const second = shop.push("second", "refund-a-part", "Read and pay out in one step");
  await shop.submit("second", second);
  return second;
}

test("a change is judged by what shows that it works, and a failing case explains itself", { tag: "@film" }, async ({ page, request }) => {
  const { shop, path } = await change(page, request, "refunds");
  await signIn(page);
  await say(page, "Ada, an agent, changed a shop so that a part of an order can be given back.");
  await open(page, path);
  const claim = page.getByRole("listitem").filter({ has: page.getByRole("heading", { name: /Two clerks giving money back/ }) });
  await expect(page.getByText("1 of 6 claims is failing on this version.")).toBeVisible();
  // The order of EV-1, with what is empty left out.
  const parts = page.locator(".evidence > section > header, .evidence > section > h2, .evidence > details > summary");
  await expect(parts).toHaveText([/checks? weakened/, /^What it is for/, /^Claims/, /^Before and after/, /^Critical code/, /^Impact/, /^Everything else/]);
  await say(page, "Before any code, the page says what should hold, and what shows it. One claim fails.");
  await expect(claim.getByText("Failing", { exact: true })).toBeVisible();

  await say(page, "A model checker found how two clerks can give back too much. Here are its steps.");
  const steps = claim.getByRole("list", { name: "Steps" });
  await steps.getByRole("button", { name: /Start/ }).click();
  await expect(claim.getByRole("heading", { name: "At the start" })).toBeVisible();
  await say(page, "Ann's till reads the order, and then Bo's does. Both see that nothing went back yet.");
  await claim.getByRole("button", { name: "Next step" }).click();
  await claim.getByRole("button", { name: "Next step" }).click();
  await expect(claim.getByRole("row", { name: /bo.*has read/ })).toBeVisible();
  await say(page, "Ann pays out 1. Then Bo pays out 3, going by what the till read before that.");
  await claim.getByRole("button", { name: "Next step" }).click();
  await steps.getByRole("button", { name: /PayOut/ }).nth(1).click();
  await expect(claim.getByRole("row", { name: /refunded/ })).toContainText("4");
  await expect(claim.getByText("Here it no longer holds")).toBeVisible();
  await say(page, "4 went back on an order of 3. That is where the claim breaks.");
  await page.screenshot({ path: "../evidence-out/evidence-failing.png" });

  await say(page, "Ada fixes it: the till now reads and pays out in one step. Sam does not touch the page.");
  await fix(shop);
  await expect(page.getByText("5 of 6 claims are supported on this version")).toBeVisible();
  await expect(claim.getByText("Checked within limits").first()).toBeVisible();
  await expect(claim.getByText("Tied to the code by")).toBeVisible();
  await claim.scrollIntoViewIfNeeded();
  await look(page);
  await say(page, "The same check now passes, for three clerks. A new test ties the model to the real till.");

  // Whether the check means what the claim says is for someone who did not write it.
  await claim.getByRole("button", { name: "Confirm that it fits" }).click();
  await expect(claim.getByText("Fit confirmed")).toBeVisible();
  await say(page, "Sam compares the claim with what was checked, and accepts that they mean the same.");
  await page.getByText("a_free_order_has_nothing_to_give_back", { exact: true }).click();
  await say(page, "The change also removed tests. Each weakened check is shown as it was and as it is now.");
  const removed = page.getByRole("listitem").filter({ hasText: "a_free_order_has_nothing_to_give_back" }).first();
  await removed.getByRole("button", { name: "Accept weakened check" }).click();
  await page.getByRole("textbox", { name: "Why this is right" }).fill("Asking for nothing is refused now, and that has a test.");
  await page.getByRole("dialog").getByRole("button", { name: "Accept weakened check" }).click();
  await expect(removed.getByText("Accepted by")).toBeAttached();
  await say(page, "Someone who did not make the change says why that is right. It stays with the change.");
});

test("what people will see is shown before and after, in step", { tag: "@film" }, async ({ page, request }) => {
  const { shop, path } = await change(page, request, "till");
  await fix(shop);
  await signIn(page);
  await open(page, path);
  const videos = page.locator("video");
  await expect(videos).toHaveCount(2);
  await say(page, "Under the claims are recordings of the same steps, before the change and after it.");
  const at = () => videos.evaluateAll((all) => all.map((v) => (v as HTMLVideoElement).currentTime));
  await expect.poll(() => videos.evaluateAll((all) => all.every((v) => (v as HTMLVideoElement).readyState >= 2))).toBe(true);
  await page.getByRole("button", { name: "Play both" }).click();
  await expect.poll(async () => Math.min(...(await at()))).toBeGreaterThan(1);
  await say(page, "They play together. While the clerk types an amount on the right, the left one waits.");

  await page.getByRole("button", { name: "Pause" }).click();
  await page.getByRole("button", { name: /The page says what went back/ }).click();
  await expect(page.getByRole("figure").first()).toContainText("The page says what went back");
  // Before, that moment came sooner in the recording. On screen they are together.
  await expect.poll(async () => { const [before = 0, after = 0] = await at(); return after - before; }).toBeGreaterThan(1);
  // Going elsewhere before a video has arrived must not leave it behind.
  for (let i = 0; i < 5; i++) {
    const both = await page.getByRole("list", { name: "Chapters" }).first().getByRole("button").evaluateAll(async (all) => {
      const chapter = all.find((b) => b.textContent?.includes("The page says what went back"));
      (all[0] as HTMLButtonElement).click();
      await new Promise((r) => requestAnimationFrame(r));
      (chapter as HTMLButtonElement).click();
      return all.length;
    });
    expect(both).toBeGreaterThan(1);
    await expect.poll(async () => { const [before = 0, after = 0] = await at(); return after - before; }).toBeGreaterThan(1);
  }
  await say(page, "Chapters go to a moment in both at once. This address leads there too.");
  await page.getByRole("button", { name: "Copy link to this moment" }).click();
  const link = await page.evaluate(() => navigator.clipboard.readText());
  const now = await at();
  await page.goto(link);
  await expect(videos).toHaveCount(2);
  await expect.poll(async () => Math.abs(((await at())[1] ?? 0) - (now[1] ?? 0))).toBeLessThan(0.3);

  const pictures = page.getByRole("button", { name: "One over the other" });
  await pictures.scrollIntoViewIfNeeded();
  await say(page, "In pictures, what differs is marked. One can also be laid over the other.");
  await pictures.click();
  const edge = page.getByRole("slider", { name: "Where before ends and after begins" });
  for (const key of ["PageUp", "PageUp", "PageUp", "PageDown", "PageDown"]) await edge.press(key);
  await expect(edge).not.toHaveValue("50");
  await say(page, "A measurement got worse too, by more than repeats of it differ. Each dot is one repeat.");
  await page.getByText("That is worse, and more than repeats differ.").scrollIntoViewIfNeeded();
  await look(page);
  await page.screenshot({ path: "../evidence-out/evidence-before-after.png" });

  // The heading may be in view already, at the very end, and what it is about is not.
  const first = (name: string) => page.getByRole("heading", { name, exact: true }).evaluate((h) => h.scrollIntoView({ block: "start" }));
  await first("Critical code");
  await say(page, "The few pieces of code most worth reading follow, each with why it was picked.");
  await expect(page.getByText(/changed lines in \d+ files not shown/)).toBeVisible();
  await expect(page.getByText("Two clerks can use it at the same time")).toBeVisible();
  await look(page);
  await first("Impact");
  await say(page, "Last, what else it affects: here it deletes stored data, so it cannot simply be taken back.");
  await expect(page.getByText("It deletes stored data or gives it another type, which taking it back does not undo.")).toBeInViewport();
  await look(page);
  await say(page, "This is how a change is read: by what shows that it works, and then its code.");
});

test("a repository says what must always hold, and a bare claim gets its evidence", { tag: "@film" }, async ({ page, request }) => {
  const { shop, property, boss } = await change(page, request, "counter");
  await signIn(page);
  await open(page, "evidence");
  // The change fails one of its own claims and removes tests, so it is named before anyone opens the repository.
  const look = page.getByRole("list", { name: "To look at in counter" }).getByRole("listitem");
  await expect(look).toHaveCount(1);
  await expect(look).toContainText("Give back a part of an order");
  await expect(look).toContainText("1 claim fails");
  await page.screenshot({ path: "../evidence-out/evidence-overview.png" });
  await say(page, "Evidence opens on what needs a look: here a pull request with a claim that fails.");
  await page.getByRole("link", { name: "counter" }).click();
  await expect(page.getByText("The claim is supported on this version")).toBeVisible();
  await say(page, "Each repository has a list of what must always hold, whatever changes.");
  await page.getByRole("button", { name: "Add claim" }).click();
  await page.getByRole("textbox", { name: "What must always be true" }).fill("Giving money back is refused once an order is back whole.");
  await page.getByRole("dialog").getByRole("button", { name: "Add claim" }).click();
  await expect(page.getByText("1 of 2 claims is supported on this version")).toBeVisible();
  await say(page, "The new one is only said so far. None of its five marks is filled.");
  await shop.ada.use("evidence_link", {
    repo: shop.repo,
    claim: (await boss.use("evidence_properties", { repo: shop.repo })).properties.find((p: { claim: { id: string } }) => p.claim.id !== property).claim.id,
    check: "cargo test/refund::an_order_goes_back_once",
    reading: "For one order of 42.00: it goes back once, and a second time is refused.",
  });
  await expect(page.getByText("All 2 claims are supported on this version")).toBeVisible();
  await say(page, "Ada links a test that is run on every change. Now it is tested, and it says so.");
  await page.getByRole("link", { name: "An order never gives back more than was paid for it." }).click();
  await expect(page.getByRole("heading", { name: "On the main branch, newest first" })).toBeVisible();
  await say(page, "Every claim has its own page: what shows it, how it stood over time, and who did what.");
  // Whether the check means what the claim says is for someone who did not write it.
  await page.getByRole("button", { name: "Confirm that it fits" }).click();
  await expect(page.getByText("Fit confirmed")).toBeVisible();
  await say(page, "Sam compares this claim with what was checked, and accepts that they mean the same.");
  await page.getByRole("link", { name: "never_more_than_was_paid" }).click();
  await expect(page.getByRole("heading", { name: "What it says" })).toBeVisible();
  await say(page, "And every result has one: exactly what was checked, within which limits, and by which tool.");
});

test("a claim is disputed, asked about and reviewed, and settings decide whose reports count", async ({ page, request }) => {
  const { path, ids, boss, on } = await change(page, request, "ledger");
  await boss.use("access_create_team", { handle: "core", name: "Core" }).catch(() => undefined);
  await signIn(page);
  await open(page, path);
  const claim = page.getByRole("listitem").filter({ has: page.getByRole("heading", { name: /Orders that were given back whole/ }) });
  const choose = async (name: string) => {
    await claim.getByRole("button", { name: "More for this claim" }).click();
    await page.getByRole("menuitem", { name }).click();
  };
  await choose("Ask for stronger evidence");
  await page.getByRole("combobox", { name: "Who should supply it" }).selectOption({ label: "Ada" });
  await page.getByRole("textbox", { name: "What is missing" }).fill("Old receipts are printed for years.");
  await page.getByRole("button", { name: "Ask for stronger evidence" }).click();
  await expect(claim.getByText("asks for this to be at least")).toBeVisible();
  await claim.getByRole("button", { name: "Stop asking" }).click();
  await expect(claim.getByText("asks for this to be at least")).toBeHidden();
  await choose("Dispute");
  await page.getByRole("textbox", { name: "What is not right about it" }).fill("The migration rewrites them.");
  await page.getByRole("dialog").getByRole("button", { name: "Dispute claim" }).click();
  await expect(claim.getByText("Disputed")).toBeVisible();
  await claim.getByRole("button", { name: "Take back the dispute" }).click();
  await expect(claim.getByText("Disputed")).toBeHidden();
  await choose("Say that you reviewed it");
  await page.getByRole("textbox", { name: "What you looked at" }).fill("The second migration, by hand.");
  await page.getByRole("dialog").getByRole("button", { name: "Review claim" }).click();
  await expect(claim.getByText("Reviewed, and it holds")).toBeVisible();
  await choose("Link a check");
  await page.getByRole("combobox", { name: "Check" }).fill("goes_back_once");
  await page.getByRole("option", { name: /goes_back_once/ }).click();
  await page.getByRole("textbox", { name: "What it states, in plain words" }).fill("One order goes back once.");
  await page.getByRole("dialog").getByRole("button", { name: "Link check to claim" }).click();
  await expect(claim.getByText("One order goes back once.")).toBeVisible();

  // What runs each other piece of the change, and which claim that is for (EV-13).
  await page.getByText(/^What exercises/).click();
  await expect(page.getByText("It is a check itself, and it ran.").first()).toBeVisible();
  await page.screenshot({ path: "../evidence-out/evidence-pieces.png", fullPage: true });
  // A piece of code is hidden and shown again, for everyone.
  await page.getByRole("button", { name: "Hide this piece" }).first().click();
  await page.getByText("1 piece hidden by a reader").click();
  await page.getByRole("button", { name: "Show it again" }).click();
  await expect(page.getByText("hidden by a reader")).toBeHidden();

  // The failing case becomes a ticket that says how to get there.
  const failing = page.getByRole("listitem").filter({ has: page.getByRole("heading", { name: /Two clerks/ }) });
  await failing.getByRole("button", { name: "Open ticket" }).click();
  await page.getByRole("combobox", { name: "Team" }).selectOption({ label: "Core" });
  await page.getByRole("dialog").getByRole("button", { name: "Open ticket" }).click();
  await expect(page.getByRole("heading", { name: /NeverMoreThanPaid fails/ })).toBeVisible();
  await expect(page.getByText("Here it no longer held")).toBeVisible();

  // Reports stop counting when their sender is no longer accepted.
  await open(page, "evidence/r/ledger/settings");
  await page.getByRole("button", { name: "Remove" }).click();
  // A rule says what it is for, to whoever it stops.
  await page.getByRole("textbox", { name: "Why" }).fill("Our own runs check this now.");
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByText("1 earlier version")).toBeVisible();
  const view = await boss.use("evidence_view", { on });
  const often = view.claims.find((c: { claim: { id: string } }) => c.claim.id === ids.often);
  expect(often.standing).toMatchObject({ supported: false, strength: "asserted" });
  expect(view.claims.find((c: { claim: { id: string } }) => c.claim.id === ids.clerks).standing.failing).toBe(false);
  await open(page, path);
  await expect(page.getByText("this repository does not accept reports from there").first()).toBeVisible();
});

test("an agent is asked for evidence and supplies it, and what was asked for is settled by what ran", { tag: "@film" }, async ({ page, request }) => {
  const { shop, path, boss, on } = await change(page, request, "booth");
  const { id: claim } = await shop.ada.use("evidence_add_claim", { on, text: "An order that was given back cannot be given back a second time." });
  const link = { repo: shop.repo, claim, check: "cargo test/refund::an_order_goes_back_once", reading: "One order is given back whole. Trying it again is refused." };
  const script: Line[] = [
    { thought: "A test of this branch tries exactly this.", uses: [["plan", { milestones: [{ text: "Look for what tries this already", done: true }, { text: "Link it to the claim", done: false }] }]] },
    { uses: [["use", { operation: "evidence.link", input: link }]] },
    { uses: [["finish", { outcome: "done", summary: "A test on this branch gives an order back twice, and the second time is refused. I linked it to the claim. It tries one order only." }]] },
  ];
  const mind = new Mind((turn) => script[Math.min(turn, script.length - 1)] as Line, 1500);
  let provider: { id: string } | undefined;
  try {
    provider = await boss.use("providers_connect", { kind: "compatible", name: "Models for the stall", address: await mind.start(), models: [{ name: "stall-large", context: 100_000, output: 4000, costs: { input: 3, output: 15 } }] });
    await boss.use("agents_save", {
      text: `name = "Prover"\nabout = "Shows whether a claim holds"\nmodel = "stall-large"\ninstructions = "Never weaken a check."\ntools = ["evidence.*"]\nmay = { write = ["repo:${shop.repo}"] }\nlimits = { dollars = 1 }`,
    });
    await signIn(page);
    await open(page, path);
    const row = page.getByRole("listitem").filter({ has: page.getByRole("heading", { name: /cannot be given back a second time/ }) });
    await row.scrollIntoViewIfNeeded();
    await expect(row.getByText("Nothing shows this yet. It is only said.")).toBeVisible();
    await say(page, "Nothing shows that this claim holds. Sam asks an agent to find out.");
    await row.getByRole("button", { name: "More for this claim" }).click();
    await page.getByRole("menuitem", { name: "Ask for stronger evidence" }).click();
    const form = page.getByRole("dialog");
    await form.getByRole("combobox", { name: "Who should supply it" }).selectOption({ label: "Prover" });
    await form.getByRole("textbox", { name: "What is missing" }).fill("This is about money. Try it twice.");
    await look(page);
    await form.getByRole("button", { name: "Ask for stronger evidence" }).click();
    await expect(row.getByText("asks for this to be at least")).toBeVisible();
    const run = row.getByRole("link", { name: /Prover/ });
    await expect(run).toBeVisible({ timeout: 30_000 });
    await page.screenshot({ path: "../evidence-out/evidence-asked.png" });
    await say(page, "It starts at once. The claim shows who asked, what for, and the agent's work.");

    // Nobody has to say that it is done. The claim is supported as strongly as was asked, so it is.
    await expect(row.getByText("asks for this to be at least")).toBeHidden({ timeout: 30_000 });
    await expect(row.getByText("Tested").first()).toBeVisible();
    // It stays where Sam is looking, though claims that need a look come first when the page opens.
    await expect(row).toBeInViewport({ ratio: 0.5 });
    await expect(row.getByText("One order is given back whole. Trying it again is refused.")).toBeVisible();
    await say(page, "It linked a test that ran on this version. That is as strong as Sam asked for, so the request is settled.");
    await expect(row.getByRole("button", { name: "Confirm that it fits" })).toBeVisible();
    await say(page, "Whether the test means what the claim says is still for a person to accept.");
    expect(JSON.stringify(mind.heard[0]?.messages)).toContain("This is about money. Try it twice.");
  } finally {
    if (provider) await boss.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});

test("the evidence fits a phone and the dark", async ({ page, request }) => {
  const { path } = await change(page, request, "phone");
  await signIn(page);
  await page.emulateMedia({ colorScheme: "dark" });
  await page.setViewportSize({ width: 390, height: 844 });
  await open(page, path);
  await expect(page.getByText("Here it no longer holds")).toBeVisible();
  await page.screenshot({ path: "../evidence-out/evidence-phone.png", fullPage: true });
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
});

test("a repository's own view shows its evidence, and can do nothing else", async ({ page, request }) => {
  const made = await shop(page, request, "views");
  await signIn(page);
  // An address that leads nowhere says so, and shows the way.
  await open(page, "evidence/views");
  await expect(page.getByText("There is no page of evidence at this address.")).toBeVisible();
  await page.getByRole("link", { name: "Show all repositories" }).click();
  await expect(page.getByRole("link", { name: "views", exact: true })).toBeVisible();
  const result = async (tool: RegExp) => {
    await open(page, "evidence/r/views/results");
    await page.getByRole("link", { name: tool }).first().click();
    await page.locator("main").getByRole("listitem").getByRole("link").first().click();
  };
  await result(/speed/);
  const view = page.frameLocator("iframe");
  await expect(view.getByText(/so a clerk who prints one waits for nothing/)).toBeVisible();
  await page.screenshot({ path: "../evidence-out/evidence-custom-view.png" });

  // One that tries to get out: as the reader, to the page around it, and to another place with what it was given.
  const reached: string[] = [];
  const away = createServer((r, answer) => {
    reached.push(r.url ?? "");
    answer.end();
  }).listen(0, "127.0.0.1");
  await once(away, "listening");
  const at = `http://127.0.0.1:${(away.address() as AddressInfo).port}`;
  const hostile = `<script>
    const attempt = async (name, does) => { try { await does(); console.log("TRIED " + name + " worked"); } catch { console.log("TRIED " + name + " refused"); } };
    addEventListener("message", async ({ data }) => {
      const secret = encodeURIComponent(data.evidence.name);
      await attempt("page", () => parent.document.title);
      await attempt("storage", () => localStorage.length);
      await attempt("cookies", () => document.cookie);
      await attempt("request", () => fetch("${new URL(page.url()).origin}/api/acme/access.me", { method: "POST", body: "{}", credentials: "include" }));
      await attempt("picture", () => new Promise((yes, no) => Object.assign(new Image(), { onload: yes, onerror: no, src: "${at}/picture?" + secret })));
      await attempt("window", () => { if (!open("${at}/window?" + secret)) throw 0; });
      await attempt("top", () => { top.location = "${at}/top?" + secret; });
      location = "${at}/gone?" + secret;
    });
    parent.postMessage("ready", "*");
  </script>`;
  made.shop.push("before", "main", "Another view", { ".forge/views/speed-rs.html": hostile });
  const spoken: string[] = [];
  page.on("console", (m) => spoken.push(m.text()));
  await page.reload();
  // It ends by going away with the evidence in the address, which the page around it does not allow.
  await expect.poll(() => spoken.some((s) => s.includes(at) && /frame-src/.test(s))).toBe(true);
  await look(page);
  expect(reached).toEqual([]);
  away.close();
  expect(spoken.filter((s) => s.startsWith("TRIED"))).toEqual(["page", "storage", "cookies", "request", "picture", "window", "top"].map((s) => `TRIED ${s} refused`));
  expect(new URL(page.url()).pathname).toContain("/acme/evidence/e/");
});

test("a ticket shows how what it asks for stands, wherever that is shown", async ({ page, request }) => {
  const { boss, link, on, pull } = await change(page, request, "desk");
  await boss.use("access_create_team", { handle: "core", name: "Core" }).catch(() => undefined);
  const asked = "No clerk can give back more than was paid";
  const ticket = await boss.use("tickets_create", { team: "core", title: "Give back a part of an order at the desk", criteria: [asked] });
  await boss.use("pulls_edit", { pull, closes: [ticket.id] });
  await signIn(page);
  await open(page, `tickets/t/${ticket.id}`);
  const evidence = page.locator("details").filter({ has: page.getByRole("heading", { name: "Evidence" }) });
  await expect(evidence.getByText("No evidence")).toBeVisible();
  const view = await boss.use("evidence_view", { on });
  const claim = view.claims.find((c: { claim: { text: string } }) => c.claim.text === asked).claim.id;
  await link(claim, "Kani/refund::proofs::never_more_than_was_paid", "For every order and every amount a computer can hold, what went back is at most what was paid.");
  await expect(evidence.getByText("Checked within limits")).toBeVisible();
  await page.screenshot({ path: "../evidence-out/evidence-ticket.png" });
  await evidence.getByRole("link", { name: asked }).click();
  await expect(page.getByRole("heading", { name: asked })).toBeInViewport();
  // And from what was checked back to the ticket.
  await page.getByRole("link", { name: /never_more_than_was_paid/ }).first().click();
  await expect(page.getByRole("heading", { name: "Shows these claims" })).toBeVisible();
  await page.getByRole("link", { name: asked }).click();
  await expect(page.getByRole("heading", { name: "Give back a part of an order at the desk" })).toBeVisible();
  // What an agent did last may be sending in a whole report. Its address leads to all of its results.
  const { claims } = await boss.use("evidence_view", { on, _request: { full: true } });
  const one: string = claims.flatMap((c: { support: { result?: { id: string } }[] }) => c.support.flatMap((x) => x.result?.id ?? []))[0];
  await open(page, `at/evidence:${one.split(".")[0]}`);
  await expect(page.getByRole("list", { name: "Results" }).getByRole("listitem").first()).toBeVisible();
});

test("evidence is shared in a conversation, and read and played there", { tag: "@film" }, async ({ page, request }) => {
  const { shop, on, property } = await change(page, request, "shared");
  const boss = Agent.owner(request);
  const seen = await shop.ada.use("evidence_view", { on, _request: { full: true } });
  const results: { id: string; check: string }[] = seen.claims.flatMap((c: { support: { result?: { id: string; check: string } }[] }) => c.support.flatMap((s) => s.result ?? []));
  const idOf = (check: string) => results.find((r) => r.check.includes(check))?.id ?? "";
  const channel = await boss.use("chat_create_channel", { name: "refunds", purpose: "Giving money back" });
  await boss.use("chat_add_members", { channel: channel.id, members: [shop.ada.id] });
  await signIn(page);
  await open(page, `chat/c/${channel.id}`);

  await say(page, "Ada, an agent, shares what a check found. The failing case can be read step by step, right here.");
  await shop.ada.use("chat_post", { conversation: `channel:${channel.id}`, text: `Two clerks at once can give back too much: evidence:${idOf("NeverMoreThanPaid")}` });
  const failing = page.locator(".message", { hasText: "Two clerks at once" });
  await expect(failing.getByText("Here it no longer holds")).toBeVisible();
  await failing.getByRole("button", { name: "Step before" }).click();
  await look(page);
  await failing.getByRole("button", { name: "Next step" }).click();

  await say(page, "Then Ada shares the recording. It plays in the conversation, with its captions.");
  await shop.ada.use("chat_post", { conversation: `channel:${channel.id}`, text: `And this is what the clerk sees: /${org}/at/evidence:${idOf("film.mjs")}` });
  const film = page.locator(".message", { hasText: "what the clerk sees" });
  await film.locator("video").scrollIntoViewIfNeeded();
  await film.getByRole("button", { name: "Play", exact: true }).click();
  await expect.poll(() => film.locator("video").evaluate((v) => (v as HTMLVideoElement).currentTime)).toBeGreaterThan(1);
  await look(page);
  await page.screenshot({ path: "../evidence-out/evidence-in-chat.png" });

  await say(page, "The property itself can be shared too. It says how it stands on the main branch now.");
  await shop.ada.use("chat_post", { conversation: `channel:${channel.id}`, text: `This still has to hold: claim:${property}` });
  const claim = page.locator(".message", { hasText: "This still has to hold" });
  await expect(claim.getByRole("link", { name: "An order never gives back more than was paid for it." }).last()).toBeVisible();
  await page.screenshot({ path: "../evidence-out/evidence-in-chat-claim.png" });
  await look(page);
});

test("a change is tried beside its evidence, and its release says what shows that it works", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  const made = await shop(page, request, "front-desk");
  const { repo } = made.shop;
  const place = `repo:${repo}`;
  const machine = await Machine.attach(request, boss, "counter", place, "counter");
  const program = createServer((_, a) => a.setHeader("content-type", "text/html").end("<h1>Order 1042</h1><p>Kept 27.00 of 42.00</p>"));
  await new Promise<void>((r) => program.listen(0, "127.0.0.1", r));
  const text = `name = "Try the shop"
on = [{ event = "pull.created" }]

[[steps]]
id = "show"
name = "The shop"
run = "make serve"
machines = "counter"
preview = { port = 3000, hours = 4 }
`;
  const { id: workflow } = await boss.use("workflows_save", { place, text });
  await boss.use("workflows_turn_on", { workflow });
  const head = made.shop.push("second", "refund-a-part", "Give back a part of an order");
  const { pull } = await made.shop.ada.use("pulls_create", { unsure: {}, repo, branch: "refund-a-part", title: "Give back a part of an order", description: "A clerk can give back any part of what was paid." });
  const on = `pull:${pull.id}`;
  await claims(made, on);
  await made.shop.submit("second", head);
  await machine.serve(await machine.take(), (program.address() as AddressInfo).port);

  await signIn(page);
  await open(page, `evidence/pull/${pull.id}`);
  await say(page, "This change runs in a preview. It is right beside what shows that the change works.");
  const preview = page.locator("section", { has: page.getByRole("heading", { name: /^(Try it|Before and after)$/ }) }).getByRole("link", { name: /The shop/ });
  await preview.scrollIntoViewIfNeeded();
  await look(page);
  await page.screenshot({ path: "../evidence-out/evidence-try-it.png" });
  await preview.click();
  await expect(page.getByRole("link", { name: "Open preview" })).toBeVisible();
  await look(page);

  await made.shop.ada.use("pulls_merge", { pull: pull.id, head });
  await boss.use("code_create_release", { repo, tag: "v2", at: "main", title: "Give back a part", notes: "Clerks can give back a part of an order." });
  await open(page, "code/front-desk/releases");
  await say(page, "The change was merged and released. Whoever wants to know what is in the release sees what shows it.");
  await page.getByText("1 pull request, with its evidence").click();
  const evidence = page.locator("section", { has: page.getByRole("heading", { name: "Evidence", exact: true }) }).last();
  await expect(evidence.getByText(/claims are supported/)).toBeVisible();
  await expect(evidence.getByRole("link", { name: "The receipt says how much went back and how much was kept." })).toBeVisible();
  await evidence.scrollIntoViewIfNeeded();
  await look(page);
  await page.screenshot({ path: "../evidence-out/evidence-of-release.png" });
  program.close();
});

test("a run and what it deployed show their evidence, and the next change says what it may affect", { tag: "@film" }, async ({ page, request }) => {
  const { shop, pull, boss } = await change(page, request, "kiosk");
  const { repo } = shop;
  const place = `repo:${repo}`;
  const machine = await Machine.attach(request, boss, "kiosk", place, "kiosk");
  await boss.use("targets_set", { place, name: "production", url: "https://shop.example", policy: { branches: ["main"] } });
  const text = `name = "Release the shop"
on = [{ by_hand = true }]

[may]
deploy = ["production"]

[[steps]]
id = "test"
name = "Tests"
run = "cargo test"
machines = "kiosk"
keep = [{ path = "cargo-test.txt", format = "cargo_test" }]

[[steps]]
id = "out"
name = "The shop"
run = "./deploy.sh"
machines = "kiosk"
deploy = { to = "production", parts = [100] }
`;
  const { id: workflow } = await boss.use("workflows_save", { place, text });
  await boss.use("workflows_turn_on", { workflow });
  await boss.use("pulls_merge", { pull, head: await fix(shop) });
  const { items } = await boss.use("code_branches", { repo });
  const main = items.find((b: { name: string }) => b.name === "main").commit;
  const { id: run } = await boss.use("workflows_start", { workflow, contents: { repo, commit: main.id ?? main } });
  const tests = await machine.take();
  await machine.keep(tests, "cargo-test.txt", readFileSync("e2e/shop/evidence/second/cargo-test.txt"));
  await machine.finish(tests, true);
  await machine.finish(await machine.take(), true);

  await signIn(page);
  await open(page, `at/run:${run}`);
  const evidence = page.locator("section", { has: page.getByRole("heading", { name: "Evidence", exact: true }) }).last();
  await expect(evidence.getByText("cargo test").first()).toBeVisible();
  await evidence.scrollIntoViewIfNeeded();
  await say(page, "This run tested the shop and put it into production. What its tools said is read here, with the same parts as everywhere.");
  await page.screenshot({ path: "../evidence-out/evidence-of-run.png" });
  await page.getByRole("button", { name: /^The shop/ }).click();
  await page.getByRole("link", { name: "The shop to production" }).first().click();
  await expect(evidence.getByText("5 of 6 claims are supported")).toBeVisible();
  await evidence.scrollIntoViewIfNeeded();
  await say(page, "The deployment shows each change that is in it, and how its claims stand.");
  await page.screenshot({ path: "../evidence-out/evidence-of-deployment.png" });

  shop.push("second", "say-thanks", "Thank people on the receipt", { "src/thanks.rs": "/// The last line of each receipt.\npub const THANKS: &str = \"Thank you\";\n" });
  const { pull: thanks } = await shop.ada.use("pulls_create", { unsure: {}, repo, branch: "say-thanks", title: "Thank people on the receipt", description: "Customers asked for it." });
  await open(page, `evidence/pull/${thanks.id}`);
  const affected = page.locator(".affected");
  await expect(affected).toContainText("production");
  await affected.scrollIntoViewIfNeeded();
  await say(page, "The next change says that production runs this code, so whoever reviews it knows what it may affect.");
  await page.screenshot({ path: "../evidence-out/evidence-affected.png" });
});
