// What a person does away from their desk, on a phone and with a finger (QUAL-7).
import type { Page } from "@playwright/test";
import { expect, test } from "./film";
import { Mind } from "./mind";
import { member } from "./person";
import { Agent, asSam, inPerson, open, signIn } from "./product";
import { Repository } from "./repository";
import { claims, shop } from "./shop";
import { Machine } from "./stand-in";
import { fits } from "./views";

test.use({ viewport: { width: 390, height: 664 }, hasTouch: true, isMobile: true, video: "off" });

test("a person sorts what came in from a phone", async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Garden", handle: "garden" }).catch(() => undefined);
  await boss.use("access_create_team", { name: "Fence", handle: "fence" }).catch(() => undefined);
  await boss.use("access_give", { place: "team:garden", to: "everyone", level: "read" }).catch(() => undefined);
  // Who works in another team can ask this one for something, and it waits until someone decides.
  const ida = await Agent.join(request, "Ida", "fence");
  for (const title of ["Water the roses", "Paint the gate", "Move the shed"]) await ida.use("tickets_create", { team: "garden", title, unrelated: true });

  await signIn(page);
  await open(page, "tickets/garden/ready");
  const tabs = page.getByRole("navigation", { name: "Tickets" });
  await tabs.getByRole("link", { name: "Triage" }).tap();
  const one = (title: string) => page.getByRole("list", { name: "Triage" }).locator(":scope > li").filter({ hasText: title });
  await expect(one("Water the roses")).toBeVisible();
  await page.screenshot({ path: "../evidence-out/phone-triage.png" });
  // One opens in place of the list. Once it is answered the next one is there.
  const here = page.getByRole("article");
  await one("Water the roses").getByRole("link").tap();
  await here.getByRole("button", { name: "Accept" }).tap();
  await expect(here.getByRole("heading", { name: "Paint the gate" })).toBeVisible();
  await here.getByRole("link", { name: "Back to the list" }).tap();
  await expect(one("Water the roses")).toHaveCount(0);
  await one("Move the shed").getByRole("link").tap();
  await here.getByRole("button", { name: "Put in backlog" }).tap();
  await expect(here.getByRole("heading", { name: "Paint the gate" })).toBeVisible();
  await here.getByRole("button", { name: "Decline" }).tap();
  await page.getByRole("textbox", { name: "Why it will not be done" }).fill("The gate goes next week.");
  await page.getByRole("dialog").getByRole("button", { name: "Decline" }).tap();
  await expect(page.getByText("Nothing to decide")).toBeVisible();

  await tabs.getByRole("link", { name: "Ready" }).tap();
  const row = page.getByRole("listitem").filter({ has: page.getByRole("link", { name: "Water the roses" }) });
  await expect(row).toBeVisible();
  await expect(page.getByRole("link", { name: "Move the shed" })).toHaveCount(0);
  // The box, the id and the name share the first line.
  const [box, name] = await Promise.all([row.getByRole("checkbox").boundingBox(), row.getByRole("link").boundingBox()]);
  expect(Math.abs((box?.y ?? 0) - (name?.y ?? 99))).toBeLessThan(16);
  await page.screenshot({ path: "../evidence-out/phone-ready.png" });

  // The open tab is in sight, also when it is one of the last.
  await open(page, "tickets/garden/workflow");
  await expect(tabs.getByRole("link", { name: "Statuses and fields" })).toBeInViewport({ ratio: 0.95 });
});

const shot = (page: Page, name: string) => page.screenshot({ path: `../evidence-out/phone-${name}.png` });
const place = (page: Page, name: string) => page.getByRole("navigation", { name: "Main screens" }).filter({ visible: true }).getByRole("link", { name });

test("a person reads and replies from a phone, and decides what an agent waits for", async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Garden", handle: "garden" }).catch(() => undefined);
  const una = await Agent.join(request, "Una", "garden");
  const me = (await boss.use("access_me", {})).id;
  const { id: channel } = await boss.use("chat_create_channel", { name: "greenhouse", purpose: "What grows under glass", members: [una.id] });
  const { message } = await una.use("chat_post", { conversation: `channel:${channel}`, text: "The tomatoes need water twice a day now." });
  await una.use("chat_post", { conversation: `thread:${message.id}`, text: "I can do the mornings." });

  await signIn(page);
  await place(page, "Chat").tap();
  await page.getByRole("link", { name: /greenhouse/ }).first().tap();
  const said = page.getByRole("article").filter({ hasText: "The tomatoes need water" }).first();
  await expect(said).toBeVisible();
  // Enter starts a new line here, so the button sends.
  await page.getByRole("textbox", { name: "Write to greenhouse" }).fill("Good to know.\nThank you.");
  await page.getByRole("button", { name: "Send", exact: true }).tap();
  // It is shown in the lines that it was written in.
  await expect(page.getByRole("article").getByText("Good to know.\nThank you.")).toBeVisible();
  const two = page.getByRole("article").locator("p", { hasText: "Good to know." }).last();
  // What was sent takes the place of what was waiting to be sent, so it is measured until it is there.
  await expect.poll(() => two.evaluate((x) => x.getClientRects().length && x.clientHeight / Number.parseFloat(getComputedStyle(x).lineHeight))).toBeCloseTo(2, 0);
  await shot(page, "chat");
  await fits(page, "the conversation");
  await said.getByRole("link", { name: "1 reply" }).tap();
  const thread = page.getByLabel("Thread", { exact: true });
  await expect(thread.getByText("I can do the mornings.")).toBeInViewport();
  await thread.getByRole("textbox").fill("Then I do the evenings.");
  await thread.getByRole("button", { name: "Send", exact: true }).tap();
  await expect(thread.getByRole("article").filter({ hasText: "Then I do the evenings." })).toBeInViewport();
  await shot(page, "thread");
  await fits(page, "the thread");

  await una.use("decisions_ask", {
    conversation: `channel:${channel}`,
    question: "It freezes tonight. Do we heat the greenhouse?",
    options: [
      { label: "Heat it", consequence: "It costs about 9.00 for one night" },
      { label: "Cover the plants", consequence: "Free, and the basil may not live" },
    ],
    recommended: 0,
    ask: [me],
  });
  await place(page, "Inbox").tap();
  const asked = page.locator(".home-row", { hasText: "It freezes tonight" });
  await fits(page, "the first screen");
  await asked.getByRole("link").tap();
  // It opens in place of the list. An option is chosen first, and then given as the answer.
  await expect(page.getByRole("article")).toContainText("Free, and the basil may not live");
  await page.getByRole("radio", { name: "Cover the plants" }).tap();
  await expect(page.getByRole("radio", { name: "Cover the plants" })).toBeChecked();
  await shot(page, "decision");
  await fits(page, "the decision");
  await page.getByRole("button", { name: "Answer Cover the plants" }).tap();
  await expect(page.getByText("Answered: Cover the plants")).toBeVisible();
  await expect(page.getByRole("article").filter({ hasText: "It freezes tonight" })).toHaveCount(0);
  await expect(asked).toHaveCount(0);
});

test("a person takes and finishes work from a phone's first screen", async ({ page, request, browser }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Garden", handle: "garden" }).catch(() => undefined);
  // Someone of their own, because the first screen of the owner is full of what other scripts left.
  const noa = await member(browser, "Noa Lund");
  await boss.use("access_give", { place: "team:garden", to: { member: noa.id }, level: "write" });
  await boss.use("tickets_create", { team: "garden", title: "Oil the hinges of the greenhouse", assignee: noa.id });
  await page.context().addCookies(noa.cookies);
  await open(page, "home");
  const waiting = page.locator(".home-row", { hasText: "Oil the hinges" });
  await waiting.getByRole("link").tap();
  const settling = page.getByRole("article");
  await settling.getByRole("button", { name: /^Take ticket/ }).tap();
  await expect(settling).toContainText("You are working on this ticket.");
  await shot(page, "now");
  await settling.getByRole("button", { name: /^Finish/ }).tap();
  await expect(waiting).toHaveCount(0);
});

test("a person reviews a change from a phone: what shows that it works, its code, and an answer", async ({ page, request, browser }) => {
  const made = await shop(page, request, "phone-review");
  const noa = await member(browser, "Noa Levi");
  await made.boss.use("access_give", { place: `repo:${made.shop.repo}`, to: { member: noa.id }, level: "manage" });
  const first = made.shop.push("first", "refund-a-part", "Give back a part of an order");
  const { pull } = await made.shop.ada.use("pulls_create", { unsure: {}, repo: made.shop.repo, branch: "refund-a-part", title: "Give back a part of an order", description: "Customers often return one thing out of several." });
  await claims(made, `pull:${pull.id}`);
  await made.shop.submit("first", first);

  await page.context().addCookies(noa.cookies);
  await open(page, `pulls/${pull.id}`);
  await expect(page.getByText("1 of 6 claims is failing on this version.")).toBeVisible();
  await shot(page, "review");
  await fits(page, "the review");
  // The failing claim is opened from the summary, and its steps are followed one by one.
  const steps = page.getByRole("list", { name: /steps/i }).first();
  await steps.scrollIntoViewIfNeeded();
  await shot(page, "failing");
  await page.getByRole("navigation", { name: "Parts of the pull request" }).getByRole("link", { name: "Code" }).tap();
  const file = page.locator('details[id="file-src/refund.rs"]');
  await expect(file).toBeVisible();
  await file.scrollIntoViewIfNeeded();
  await shot(page, "code");
  await fits(page, "the code");
  await file.getByRole("checkbox", { name: "Viewed" }).tap();
  await expect(page.getByText(/^1 of \d+ viewed$/)).toBeVisible();
  await page.getByRole("button", { name: "Request changes" }).first().tap();
  await page.getByRole("dialog").getByRole("textbox").fill("Two clerks can give back too much.");
  await shot(page, "answer");
  await page.getByRole("dialog").getByRole("button", { name: "Request changes" }).tap();
  await expect.poll(async () => JSON.stringify(await made.boss.use("pulls_get", { pull: pull.id }))).toContain("Two clerks can give back too much.");
});

test("a person comments on one line from a phone, and approves and merges the change", async ({ page, request, browser }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Garden", handle: "garden" }).catch(() => undefined);
  const ola = await Agent.join(request, "Ola", "garden");
  const noa = await member(browser, "Noa Berg");
  const code = await Repository.create(boss, "phone-merge");
  const repo = code.id;
  code.push("The first prices", { "prices.txt": "tea 300\ncoffee 420\n" });
  await boss.use("access_give", { place: `repo:${repo}`, to: { member: ola.id }, level: "write" });
  await boss.use("access_give", { place: `repo:${repo}`, to: { member: noa.id }, level: "write" });
  await asSam(request, "code_set_rule", { repo, rule: { pattern: "main", push: "nobody", approvals: 1, review: { threads: true } }, reason: "Someone else looks at every change." });
  code.git("checkout", "-q", "-b", "dearer-tea");
  code.push("Tea costs more", { "prices.txt": "tea 350\ncoffee 420\n" });
  const { pull } = await ola.use("pulls_create", { repo, branch: "dearer-tea", title: "Tea costs more", description: "The new harvest is dearer.", unsure: {} });

  await page.context().addCookies(noa.cookies);
  await open(page, `pulls/${pull.id}/code`);
  const file = page.locator('details[id="file-prices.txt"]');
  // The first one is the line as it was, and the other the line as it is now.
  await file.getByRole("button", { name: "Line 1", exact: true }).last().tap();
  await file.getByRole("textbox", { name: "Comment" }).fill("Do the shops know?");
  await expect(file.getByText("For more lines, use Comment on lines.")).toBeVisible();
  await shot(page, "line");
  await fits(page, "a comment on a line");
  await file.getByRole("button", { name: "Add to your review" }).tap();
  // It would go out with the review, and does not have to wait for that.
  await page.getByRole("button", { name: "Send them now" }).tap();
  const said = file.getByRole("article", { name: "Comment", exact: true });
  await expect(said).toContainText("Do the shops know?");
  const { threads } = await ola.use("pulls_threads", { pull: pull.id });
  expect(threads[0].on).toMatchObject({ path: "prices.txt", side: "after", from: 1, to: 1 });
  await ola.use("chat_post", { conversation: `thread:${threads[0].id}`, text: "Since Monday." });
  await expect(said).toContainText("Since Monday.");
  await said.getByRole("button", { name: "Resolve" }).tap();
  await expect(said.getByRole("button", { name: "Resolve" })).toHaveCount(0);

  await page.getByRole("button", { name: "Approve" }).first().tap();
  await page.getByRole("dialog").getByRole("button", { name: "Approve" }).tap();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await shot(page, "approved");
  await page.getByRole("button", { name: "Merge", exact: true }).tap();
  // It is final, so it says first how to take it back.
  await expect(page.getByRole("alertdialog")).toContainText("To take it back later, press Revert");
  await shot(page, "merge");
  await page.getByRole("alertdialog").getByRole("button", { name: "Merge" }).tap();
  await expect(page.locator(".facts").getByText("Merged").first()).toBeVisible();
  await expect.poll(async () => (await boss.use("pulls_get", { pull: pull.id })).pull.state).toBe("merged");
  await fits(page, "the merged change");
});

test("a person steers and stops an agent at work from a phone", async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Garden", handle: "garden" }).catch(() => undefined);
  // It looks at the same list again and again, so somebody has to step in.
  const mind = new Mind(() => ({ thought: "I look once more.", uses: [["use", { operation: "tickets.list", input: { team: "garden" } }]] }), 700);
  const provider = await boss.use("providers_connect", {
    kind: "compatible",
    name: "Models for the garden",
    address: await mind.start(),
    models: [{ name: "garden-small", context: 100_000, output: 4000, costs: { input: 1, output: 5 } }],
  });
  try {
    await boss.use("agents_save", { text: `name = "Gardener"\nabout = "Looks after the garden"\nmodel = "garden-small"\ntools = ["tickets.*"]\nmay = { write = ["team:garden"] }\ninstructions = "Look first."\n` });
    const text = `name = "Look around"\n\n[[on]]\nby_hand = true\n\n[[steps]]\nid = "look"\nagent = { agent = "gardener", task = "See what is open." }\n`;
    const { id: workflow } = await boss.use("workflows_save", { place: "team:garden", text });
    await boss.use("workflows_turn_on", { workflow });
    const { id: run } = await boss.use("workflows_start", { workflow });
    const state = async () => (await boss.use("runs_get", { run })).run.state;

    await signIn(page);
    await place(page, "Agents").tap();
    const lane = page.locator(".lane").filter({ hasText: "Look around" });
    await expect(lane).toBeVisible();
    await shot(page, "agents");
    await fits(page, "the agents");
    await lane.locator(".work-open").first().tap();
    const work = page.getByRole("dialog");
    await expect(work.getByRole("textbox", { name: "Write a comment" })).toBeVisible();
    await shot(page, "agent");
    await work.getByRole("textbox", { name: "Write a comment" }).fill("The list does not change. Finish now.");
    await work.getByRole("button", { name: "Send", exact: true }).tap();
    await expect.poll(() => JSON.stringify(mind.heard.at(-1)?.messages)).toContain("The list does not change.");
    await work.getByRole("button", { name: /^Pause/ }).tap();
    await expect.poll(state).toBe("paused");
    await work.getByRole("button", { name: /^Resume/ }).tap();
    await expect.poll(state).toBe("running");
    await work.getByRole("button", { name: /^Cancel|^Stop/ }).first().tap();
    const sure = page.getByRole("alertdialog");
    if (await sure.isVisible()) await sure.getByRole("button", { name: /^Cancel run|^Stop/ }).tap();
    await expect.poll(state).toBe("cancelled");
  } finally {
    await boss.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
});

test("a person looks into a failed run from a phone, starts it again, and lets a deployment out", async ({ page, request }) => {
  const boss = Agent.owner(request);
  const repo = await Repository.create(boss, "snack-bar");
  const at = `repo:${repo.id}`;
  const machine = await Machine.attach(request, boss, "kiosk", at);
  const text = `name = "Test the kiosk"\non = [{ by_hand = true }]\n[[steps]]\nid = "test"\nname = "Tests"\nrun = "make test"\n`;
  const { id: tests } = await boss.use("workflows_save", { place: at, text, on: true });
  const { id: run } = await boss.use("workflows_start", { workflow: tests });
  const step = await machine.take();
  await machine.say(step, `${Array.from({ length: 60 }, (_, i) => `GET /ticket/${i}/with/a/rather/long/address/that/does/not/fit/on/a/phone 200`).join("\n")}\nerror: the printer has no paper\n1 test failed\n`);
  await machine.finish(step, false, { note: "The command ended with 1.", by_command: true });

  await signIn(page);
  await open(page, `workflows/run/${run}`);
  await expect(page.getByRole("button", { name: "Run again from the failure" })).toBeInViewport();
  await page.locator('.log-line[data-error="true"]').scrollIntoViewIfNeeded();
  await shot(page, "log");
  await fits(page, "the run");
  await page.getByRole("button", { name: "Run again from the failure" }).tap();
  await expect(page).not.toHaveURL(new RegExp(run));
  await machine.finish(await machine.take(), true);
  await expect(page.locator(".facts").getByText("Succeeded")).toBeVisible();

  await boss.use("targets_set", { place: at, name: "production", url: "https://kiosk.example", policy: { approvals: 1, own: true, branches: ["main"] } });
  const release = `name = "Release the kiosk"\non = [{ by_hand = true }]\n[may]\ndeploy = ["production"]\n[[steps]]\nid = "out"\nname = "The kiosk"\nrun = "./deploy.sh"\ndeploy = { to = "production", parts = [10, 100], minutes = 30 }\n`;
  repo.push("Open the kiosk", { ".forge/workflows/release.toml": release, "deploy.sh": "echo deploy" });
  const { files } = await boss.use("workflows_in_code", { repo: repo.id });
  const workflow = (await boss.use("workflows_list", { place: at })).items.find((w: { id: string }) => w.id !== tests).id;
  if (files[0].waits) await inPerson(page, "workflows_accept", { workflow, version: files[0].waits.version });
  await open(page, `workflows/w/${workflow}`);
  await page.getByRole("button", { name: "Start" }).tap();
  await page.getByRole("link", { name: "The kiosk to production" }).tap();
  await page.getByRole("button", { name: "Approve deployment" }).tap();
  await page.getByRole("dialog").getByRole("button", { name: "Approve deployment" }).tap();
  await machine.finish(await machine.take(), true);
  await expect(page.locator(".facts").getByText("10% out")).toBeVisible();
  await shot(page, "deployment");
  await fits(page, "the deployment");
  await page.getByRole("button", { name: "To everyone now" }).tap();
  await machine.finish(await machine.take(), true);
  await expect(page.locator(".facts").getByText("Live")).toBeVisible();
});
