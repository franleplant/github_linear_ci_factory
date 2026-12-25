import { randomBytes } from "node:crypto";
import { type IncomingHttpHeaders, createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { expect, look, say, test } from "./film";
import { Agent, open, signIn, goTo } from "./product";

test("a person watches agents work, with who did what and how, and never presses reload", { tag: "@film" }, async ({ page, request }) => {
  const mark = randomBytes(3).toString("hex");
  await signIn(page);
  await goTo(page, "Activity");
  await page.getByRole("navigation", { name: "Which activity" }).getByRole("link", { name: "Agents" }).click();
  await say(page, "Sam keeps this page open. It shows what agents do in the organization, as they do it.");

  await Agent.owner(request).use("access_create_team", { name: "Core", handle: "core" }).catch(() => undefined);
  const agent = await Agent.join(request, `Scout ${mark}`, "core");
  const title = `Find slow queries ${mark}`;
  const told = page.getByRole("list", { name: "Activity" }).getByRole("listitem").filter({ has: page.getByRole("link", { name: title }) });
  await say(page, "Elsewhere, an agent writes down a ticket over MCP.");
  const ticket = await agent.use("tickets_create", { team: "core", title });
  await expect(told.first()).toContainText(`Scout ${mark}`);
  await expect(told.first()).toContainText("added it");
  await expect(told.first()).toContainText("over MCP");
  await look(page);
  await say(page, "Then it claims the ticket and starts.");
  const held = await agent.use("tickets_claim", { ticket: ticket.id });
  await expect(told.filter({ hasText: "took it" }).first()).toBeVisible();
  await look(page);
  await agent.use("tickets_note", { ticket: ticket.id, epoch: held.hold.epoch, progress: "Two queries take longer than a second." });
  await expect(told.filter({ hasText: "wrote a note" }).first()).toBeVisible();
  await say(page, "Every line leads to the work itself, which is just as current.");
  await page.getByRole("link", { name: title }).first().click();
  await expect(page.getByText("Two queries take longer than a second.")).toBeVisible();
  await agent.use("tickets_finish", { ticket: ticket.id, epoch: held.hold.epoch });
  await expect(page.locator("header").getByText("Done", { exact: true })).toBeVisible();
  await page.screenshot({ path: "../evidence-out/watching.png" });

  // What people do is told apart, and older pages can be reached.
  await open(page, "activity/people");
  await expect(page.getByRole("list", { name: "Activity" })).toBeVisible();
  // Sam added the agent, and that is here, in a sentence about it. What the agent did is not.
  await expect(page.getByRole("list", { name: "Activity" }).getByRole("listitem").filter({ has: page.getByRole("link", { name: `Scout ${mark}` }) }).first()).toContainText("added");
  await expect(page.getByRole("list", { name: "Activity" }).getByRole("link", { name: title })).toHaveCount(0);
});

test("a person connects another service, and sees a request that did not arrive and sends it again", { tag: "@film" }, async ({ page, request }) => {
  // Another service, which can be out of order.
  let works = true;
  const got: { headers: IncomingHttpHeaders; body: string }[] = [];
  const service = createServer((q, r) => {
    let body = "";
    q.on("data", (d) => (body += d));
    q.on("end", () => {
      if (works) got.push({ headers: q.headers, body });
      r.writeHead(works ? 204 : 503).end();
    });
  });
  await new Promise<void>((ready) => service.listen(0, "127.0.0.1", ready));
  const url = `http://127.0.0.1:${(service.address() as AddressInfo).port}/plumbline`;
  try {
    await signIn(page);
    await goTo(page, "Outgoing requests");
    await say(page, "Sam's own website should know when a team is created.");
    await page.getByRole("button", { name: "New outgoing address" }).first().click();
    await page.getByRole("textbox", { name: "Name" }).fill("Our site");
    await page.getByRole("textbox", { name: "Web address" }).fill(url);
    await page.getByRole("textbox", { name: "Only these events" }).fill("team.created");
    await page.getByRole("button", { name: "Add address" }).click();
    await expect(page.getByRole("heading", { name: "Our site" })).toBeVisible();

    await say(page, "First a test, to see whether requests arrive.");
    await page.getByRole("button", { name: "Send a test" }).click();
    const first = page.getByRole("list", { name: "Requests" }).getByRole("listitem").first();
    await expect(first).toContainText("Arrived");
    expect(got.length).toBe(1);
    expect(got[0]?.headers["webhook-signature"]).toMatch(/^v1a,/);

    await say(page, "It does. Then the website breaks, just before someone creates a team.");
    works = false;
    await Agent.owner(request).use("access_create_team", { name: "Website", handle: "website" });
    await expect(first).toContainText("A team was created.");
    await expect(first).toContainText("Trying again");
    await first.getByRole("link").click();
    await expect(page.getByText("It answered with status 503.")).toBeVisible();
    await say(page, "Plumbline says what went wrong, shows exactly what it sent, and keeps trying by itself.");
    await page.screenshot({ path: "../evidence-out/outgoing.png" });

    works = true;
    await say(page, "The website is repaired. Sam does not want to wait for the next attempt.");
    await page.getByRole("button", { name: "Send again" }).click();
    await expect(page.getByText("It arrived.", { exact: true })).toBeVisible();
    expect(got.length).toBe(2);
    const [one, two] = got;
    expect(two?.headers["webhook-id"]).not.toBe(one?.headers["webhook-id"]);
    expect(JSON.parse(two?.body ?? "{}").type).toBe("team.created");

    await page.getByRole("navigation", { name: "Where this is" }).getByRole("link", { name: "Our site" }).click();
    await page.getByRole("button", { name: "Stop sending" }).click();
    await expect(page.locator("header").getByText("Stopped", { exact: true })).toBeVisible();
    await say(page, "Sending can be stopped at any time, and started again.");
  } finally {
    service.close();
  }
});

test("an open page asks nothing while others work on something else, and shows at once what concerns it", async ({ page, request }) => {
  const mark = randomBytes(3).toString("hex");
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Core", handle: "core" }).catch(() => undefined);
  const channel = (await boss.use("chat_create_channel", { name: `quiet-${mark}` })) as unknown as { id: string };
  const { id } = await boss.use("tickets_create", { team: "core", title: `Watched ${mark}` });
  await boss.use("access_create_team", { name: `Else ${mark}`, handle: `else-${mark}` });
  // Someone who holds nothing. What a person or agent finds while they hold a ticket is shown with that ticket.
  const other = await Agent.join(request, `Other ${mark}`, `else-${mark}`);
  const asked: string[] = [];
  page.on("request", (r) => {
    const op = /\/api\/v1\/[^/]+\/([\w.]+)$/.exec(new URL(r.url()).pathname)?.[1];
    if (op) asked.push(op);
  });
  await signIn(page);
  for (const [path, change, seen] of [
    [`chat/c/${channel.id}`, () => boss.use("chat_post", { conversation: `channel:${channel.id}`, text: `Hello ${mark}` }), `Hello ${mark}`],
    [`tickets/t/${id}`, () => boss.use("tickets_update", { ticket: id, title: `Renamed ${mark}` }), `Renamed ${mark}`],
  ] as const) {
    await open(page, path);
    await expect(page.locator("main h1").first()).toBeVisible();
    // Until it has all it shows.
    await expect(async () => {
      const before = asked.length;
      await page.waitForTimeout(1500);
      expect(asked.length).toBe(before);
    }).toPass({ timeout: 15_000 });
    const before = asked.length;
    for (let n = 0; n < 30; n++) await other.use("tickets_create", { team: `else-${mark}`, title: `Other ${n}` });
    await page.waitForTimeout(1000);
    // Each of the thirty can be behind something at the side of the page, such as a count, but not behind everything.
    expect(asked.slice(before), "what the page asked while nothing of it changed").toEqual([]);
    await change();
    await expect(page.getByText(seen).first()).toBeVisible({ timeout: 1500 });
  }
});

test("what a person does shows at once, and the page asks only for what that changed", async ({ page, request }) => {
  const mark = randomBytes(3).toString("hex");
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Core", handle: "core" }).catch(() => undefined);
  const { id } = await boss.use("tickets_create", { team: "core", title: `Done here ${mark}` });
  const channel = (await boss.use("chat_create_channel", { name: `react-${mark}` })) as unknown as { id: string };
  await boss.use("chat_post", { conversation: `channel:${channel.id}`, text: `Good news ${mark}` });
  // A connection that went silent, although nobody said that it ended.
  await page.addInitScript(() => {
    const add = EventSource.prototype.addEventListener;
    EventSource.prototype.addEventListener = function (this: EventSource, kind: string, heard: EventListener) {
      add.call(this, kind, (e: Event) => "silent" in window || heard(e));
    } as typeof add;
  });
  const asked: string[] = [];
  page.on("request", (r) => {
    const op = /\/api\/v1\/[^/]+\/([\w.]+)$/.exec(new URL(r.url()).pathname)?.[1];
    if (op) asked.push(op);
  });
  const quiet = () =>
    expect(async () => {
      const before = asked.length;
      await page.waitForTimeout(1500);
      expect(asked.length).toBe(before);
    }).toPass({ timeout: 15_000 });
  await signIn(page);
  await open(page, `tickets/t/${id}`);
  await quiet();
  const all = new Set(asked).size;
  asked.length = 0;
  await page.getByRole("button", { name: /^Take ticket/ }).click();
  await expect(page.getByRole("button", { name: /^Finish/ })).toBeVisible();
  await page.waitForTimeout(1000);
  // It shows about thirty things. One's own account is not in the log of the organization, and is asked for each time.
  expect(all).toBeGreaterThan(20);
  expect(asked.length, asked.join(" ")).toBeLessThan(15);
  expect(asked).not.toContain("tickets.conflicts");

  await quiet();
  await page.evaluate(() => Object.assign(window, { silent: true }));
  await page.getByRole("button", { name: /^Finish/ }).click();
  await expect(page.getByRole("button", { name: /^Finish/ })).toBeHidden({ timeout: 6000 });

  // A reaction shows before the server has it, and is taken back if it is refused.
  await open(page, `chat/c/${channel.id}`);
  const message = page.locator("article.message").filter({ hasText: `Good news ${mark}` });
  const mine = message.locator(".reactions").getByRole("button", { name: /^👍 1/ });
  let answer: () => void = () => undefined;
  const wait = new Promise<void>((done) => (answer = done));
  await page.route("**/chat.react", async (route) => {
    await wait;
    await route.fulfill({ status: 403, json: { code: "forbidden", message: "Not here." } });
  });
  await message.hover();
  await message.getByRole("button", { name: "React with 👍" }).click();
  await expect(mine).toHaveAttribute("aria-pressed", "true");
  answer();
  await expect(page.getByText("Not here.")).toBeVisible();
  await expect(mine).toHaveCount(0);
  await page.unroute("**/chat.react");
  await message.hover();
  await message.getByRole("button", { name: "React with 👍" }).click();
  await quiet();
  await expect(mine).toHaveAttribute("aria-pressed", "true");
});

test("claiming, finishing and saving show before the server has answered, and are taken back with the reason if it refuses", async ({ page, request }) => {
  const mark = randomBytes(3).toString("hex");
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Core", handle: "core" }).catch(() => undefined);
  const { id } = await boss.use("tickets_create", { team: "core", title: `At once ${mark}` });
  await signIn(page);
  await open(page, `tickets/t/${id}`);
  const header = page.locator("main header").first();
  const title = page.locator("main h1").first();
  const claim = page.getByRole("button", { name: /^Take ticket/ });
  const finish = page.getByRole("button", { name: /^Finish/ });
  const edit = page.getByRole("button", { name: "Edit", exact: true });

  let reasons = 0;
  // Holds back what the server says to one action until it has been seen that the page did not wait.
  const held = async (op: string, refuse: boolean, act: () => Promise<void>, seen: () => Promise<void>) => {
    let answer: () => void = () => undefined;
    const wait = new Promise<void>((done) => (answer = done));
    const why = `Not now, for reason ${++reasons}.`;
    const answered = page.waitForResponse(`**/${op}`);
    await page.route(`**/${op}`, async (route) => {
      await wait;
      await (refuse ? route.fulfill({ status: 403, json: { code: "forbidden", message: why } }) : route.continue());
    });
    await act();
    await seen();
    answer();
    await answered;
    if (refuse) await expect(page.getByText(why)).toBeVisible();
    await page.unroute(`**/${op}`);
  };
  const claimed = () => expect(header).toContainText("In progress");

  await held("tickets.claim", true, () => claim.click(), claimed);
  await expect(header).not.toContainText("In progress");
  await expect(claim).toBeVisible();
  await held("tickets.claim", false, () => claim.click(), async () => {
    await claimed();
    // Only the answer says how to go on with it.
    await expect(finish).toHaveCount(0);
  });
  await expect(finish).toBeVisible();

  const rename = async (to: string) => {
    await edit.click();
    await page.getByRole("dialog").getByRole("textbox", { name: "Title" }).fill(to);
    await page.getByRole("dialog").getByRole("button", { name: "Save" }).click();
  };
  const reads = (text: string) => async () => {
    await expect(page.getByRole("dialog")).toHaveCount(0);
    await expect(title).toHaveText(text);
  };
  await held("tickets.update", true, () => rename(`Refused ${mark}`), reads(`Refused ${mark}`));
  // It is not the title, and what was typed is still there to be saved again.
  await expect(page.getByRole("dialog").getByRole("textbox", { name: "Title" })).toHaveValue(`Refused ${mark}`);
  await expect(page.locator("main h1").first()).toHaveText(`At once ${mark}`);
  await page.getByRole("dialog").getByRole("button", { name: "Save" }).click();
  await reads(`Refused ${mark}`)();

  // Someone else changes the same field while it is saved: the person chooses.
  await held("tickets.update", false, () => rename(`Mine ${mark}`), async () => {
    await reads(`Mine ${mark}`)();
    await boss.use("tickets_update", { ticket: id, title: `Theirs ${mark}` });
  });
  await expect(page.getByText("Someone else changed this too")).toBeVisible();
  await expect(page.getByRole("dialog").getByRole("textbox", { name: "Title" })).toHaveValue(`Mine ${mark}`);
  await page.getByRole("button", { name: /^Keep mine/ }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Save" }).click();
  await reads(`Mine ${mark}`)();
  await expect(async () => expect((await boss.use("tickets_get", { ticket: id }) as unknown as { ticket: { title: string } }).ticket.title).toBe(`Mine ${mark}`)).toPass();

  const done = () => expect(header).toContainText("Done");
  await held("tickets.finish", true, () => finish.click(), done);
  await expect(finish).toBeVisible();
  await held("tickets.finish", false, () => finish.click(), done);
  await expect(page.getByRole("button", { name: /^Reopen/ })).toBeVisible();
});

test("an open page goes on in the newer release that took the place of its own", async ({ page }) => {
  await signIn(page);
  await goTo(page, "Tickets");
  await expect(page).toHaveURL(/\/tickets/);
  // The files of the open release are gone, as after an upgrade.
  const files = (u: URL) => u.pathname.startsWith("/assets/");
  await page.route(files, (r) => r.fulfill({ status: 404 }));
  let opened = 0;
  page.on("request", (r) => (opened += r.isNavigationRequest() ? 1 : 0));

  // The server still has the same release, so to open it again by itself would be of no use.
  await goTo(page, "Members");
  await expect(page.getByRole("alert")).toContainText("This page did not arrive");
  expect(opened).toBe(0);

  await page.route("/", async (r) => r.fulfill({ body: (await (await r.fetch()).text()).replaceAll("/assets/", "/assets/newer-"), contentType: "text/html" }));
  await page.route(
    (u) => /\/chat$/.test(u.pathname),
    async (r) => {
      await page.unroute(files);
      await r.continue();
    },
  );
  await goTo(page, "Chat");
  await expect.poll(() => opened).toBe(1);
  await expect(page.getByRole("navigation", { name: "Channels" })).toBeVisible();
  await expect(page.getByRole("alert")).toBeHidden();
  expect(opened).toBe(1);
});
