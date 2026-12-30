// Who is here and what they may do. Named to run after the tickets, whose recording begins in an
// organization without a team.
import { createHash, randomBytes } from "node:crypto";
import { expect, look, say, test } from "./film";
import { Agent, goTo, inPerson, joinAs, open, org, signIn } from "./product";

/** A picture as a person would choose from their disk. */
const picture = Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAEAAAABAAgMAAADXB5lNAAAACVBMVEXpxGrnb1EmRlPPz/XoAAAArUlEQVR42s2TPQoDIRBGX2QLySmsc5+ElDnKHCfkQEtKL5B2sZIU6jiBFRbSaKF8j2+G+cHTi9/jmBQs9b1xEetYYbUhWYCHAW+AzQDptwPIJTwqSAUkBbGArEBqMVJBblXGUS+piTRyxCZydzzhbLt1DkJQIHgE8SDHZ5oQJNmJZYjRhtxhk382J6oOFxas2HX4JvzIoTDsLWoBCFcAPlqH7zkLcD3FvL9hFvAFoFUkxkH88/gAAAAASUVORK5CYII=", "base64");

/** Each script works alone, so whichever is first makes the team. */
async function payments(boss: Agent): Promise<void> {
  const { items } = (await boss.use("access_teams", {})) as unknown as { items: { name: string }[] };
  if (!items.some((t) => t.name === "Payments")) await boss.use("access_create_team", { name: "Payments", handle: "payments" });
}

test("an agent is a member with a sponsor, and stops when nobody answers for it", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  await payments(boss);
  const paul = await boss.use("access_add_member", { name: "Paul Meyer", kind: "person" });
  await signIn(page);

  await say(page, "Agents are members. Each has a sponsor, who answers for what it does.");
  await goTo(page, "Members");
  await page.getByRole("button", { name: "Add agent" }).click();
  await page.getByLabel("Name").fill("Iris");
  await page.getByLabel("What it is for").fill("Keeps dependencies up to date.");
  await page.getByRole("combobox", { name: "Sponsor" }).fill("Paul");
  await page.getByRole("option", { name: "Paul Meyer" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Add member" }).click();
  await expect(page.getByRole("heading", { name: "Iris" })).toBeVisible();
  await expect(page.getByText("No open work on record")).toBeVisible();
  const iris = page.url().split("/").pop() ?? "";
  await page.getByRole("button", { name: "Edit profile" }).click();
  await page.getByLabel("Choose a picture").setInputFiles({ name: "iris.png", mimeType: "image/png", buffer: picture });
  await expect(page.getByRole("dialog").locator(".avatar img")).toBeVisible();
  await page.getByRole("dialog").getByRole("button", { name: "Save" }).click();

  await say(page, "Access is given in one place, to a member or a team.");
  await open(page, "members/t/payments");
  await page.getByRole("button", { name: "Give access" }).click();
  await page.getByRole("combobox", { name: "Member or team" }).fill("Iris");
  await page.getByRole("option", { name: "Iris Agent", exact: true }).click();
  await page.getByLabel("What they can do").selectOption("write");
  await page.getByRole("dialog").getByRole("button", { name: "Give access" }).click();
  await expect(page.getByLabel("Access of Iris")).toHaveValue("write");

  await say(page, "Can it do this, and why? The answer names the rule that decides.");
  await open(page, `members/m/${iris}`);
  await page.getByLabel("What it is about").fill("team:payments");
  await page.getByRole("option", { name: /Payments/i }).click();
  await page.getByLabel("What they would do").selectOption("edit");
  await page.getByRole("button", { name: "Ask", exact: true }).click();
  await expect(page.locator(".access-answer")).toContainText("Not more than whoever answers for it");
  await expect(page.locator(".access-answer")).toContainText("No");
  await page.screenshot({ path: "../evidence-out/members-explain.png" });
  await say(page, "Paul cannot write there, so Iris cannot either. Once Paul can, it can.");
  await boss.use("access_give", { place: "team:payments", to: { member: paul.id }, level: "write" });
  await expect(page.locator(".access-answer")).toContainText("Yes");

  await say(page, "Paul leaves. Everything Paul answers for stops at once.");
  await open(page, `members/m/${paul.id}`);
  await page.getByRole("button", { name: "Remove from organization" }).click();
  await page.getByRole("alertdialog").getByRole("button", { name: "Remove from organization" }).click();
  await expect(page.getByText("Has no sponsor").or(page.locator(".row").filter({ hasText: "Iris" })).first()).toBeVisible();
  await page.getByRole("link", { name: "Iris", exact: true }).click();
  await expect(page.getByText("This agent is paused")).toBeVisible();
  await say(page, "Someone else can answer for it from now on, and it goes on with what they can do.");
  await page.getByRole("button", { name: "Answer for agent" }).click();
  await page.getByRole("alertdialog").getByRole("button", { name: "Answer for agent" }).click();
  await expect(page.getByText("This agent is paused")).toHaveCount(0);
  await expect(page.getByRole("article")).toContainText(/Works for.*Sam/);
});

test("whoever loses access is told who took it and why, and gets it back in one step", { tag: "@film" }, async ({ page, browser, request }) => {
  const boss = Agent.owner(request);
  await payments(boss);
  const theirs = await browser.newContext();
  const kemal = await theirs.newPage();
  await joinAs(kemal, request, "Kemal", "payments");
  const ticket = await boss.use("tickets_create", { team: "payments", title: "Refund twice by mistake", unrelated: true });

  await signIn(page);
  await say(page, "Kemal moves to another team, so Sam takes that access to Payments away.");
  await open(page, "members/t/payments");
  await page.getByLabel("Access of Kemal").selectOption("read");
  const dialog = page.getByRole("dialog", { name: "Take access away" });
  await expect(dialog).toContainText("Kemal has: Write. From now on: Read.");
  await say(page, "Plumbline asks why. Kemal will see the reason, and who gave it.");
  await dialog.getByLabel("Why").fill("Moved to the Shop team");
  await dialog.getByRole("button", { name: "Take access away" }).click();
  const taken = page.getByRole("list", { name: "Access taken away" });
  await expect(taken).toContainText("Moved to the Shop team");
  await page.screenshot({ path: "../evidence-out/access-taken.png" });

  // What Kemal is told on trying, in a browser of their own.
  const refused = await kemal.request.post(`/api/v1/${org}/tickets.update`, { data: { ticket: ticket.id, title: "Mine" } });
  expect(refused.status()).toBe(403);
  expect((await refused.json()).message).toContain("Sam took it away from you, with this reason: “Moved to the Shop team”.");

  await say(page, "Anyone who asks later why Kemal cannot do something gets the same answer.");
  const { id } = (await (await kemal.request.post(`/api/v1/${org}/access.me`, { data: {} })).json()).output;
  await open(page, `members/m/${id}`);
  await page.getByLabel("What it is about").fill("team:payments");
  await page.getByRole("option", { name: /Payments/i }).click();
  await page.getByLabel("What they would do").selectOption("edit");
  await page.getByRole("button", { name: "Ask", exact: true }).click();
  await expect(page.locator(".access-answer")).toContainText("Moved to the Shop team");
  await look(page);

  await say(page, "If it was a mistake, one press gives it back.");
  await open(page, "members/t/payments");
  await taken.getByRole("button", { name: "Give it back" }).click();
  await expect(taken).toHaveCount(0);
  await expect(page.getByLabel("Access of Kemal")).toHaveValue("write");
  const now = await kemal.request.post(`/api/v1/${org}/tickets.update`, { data: { ticket: ticket.id, title: "Refunded twice by mistake" } });
  expect(now.ok()).toBe(true);
  await theirs.close();
});

test("a team inside another has what the other was given, and whoever moves it sees who gains and loses", { tag: "@film" }, async ({ page, browser, request }) => {
  const boss = Agent.owner(request);
  await payments(boss);
  await boss.use("access_create_team", { name: "Refunds", handle: "refunds" });
  await boss.use("access_create_team", { name: "Strongroom", handle: "strongroom", visibility: "private" });
  await boss.use("access_give", { place: "team:strongroom", to: { team: "payments" }, level: "write" });
  const theirs = await browser.newContext();
  const noor = await theirs.newPage();
  await joinAs(noor, request, "Noor", "refunds");
  const { id } = (await (await noor.request.post(`/api/v1/${org}/access.me`, { data: {} })).json()).output;
  await boss.use("access_add_to_team", { team: "refunds", member: id });
  const reads = async () => (await noor.request.post(`/api/v1/${org}/access.team`, { data: { team: "strongroom" } })).status();
  expect(await reads()).toBe(404);

  await signIn(page);
  await say(page, "Refunds becomes a part of Payments. A team can be inside another team.");
  await open(page, "members/t/refunds");
  await page.getByRole("button", { name: "Put inside another team" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("combobox", { name: "Outer team" }).fill("Pay");
  await page.getByRole("option", { name: "Payments" }).click();
  await say(page, "Before anything changes, Plumbline shows who gains access, and to what.");
  await expect(dialog.getByRole("region", { name: "team:strongroom" })).toContainText("Noor");
  await expect(dialog.getByRole("region", { name: "team:strongroom" })).toContainText("No access, then Write");
  await page.screenshot({ path: "../evidence-out/team-inside.png" });
  await look(page);
  await dialog.getByRole("button", { name: "Put it inside" }).click();
  await expect(page.getByText("Inside Payments")).toBeVisible();
  expect(await reads()).toBe(200);

  await say(page, "The other way round would be a circle, so it is refused, and the reason shows the circle.");
  await open(page, "members/t/payments");
  await expect(page.getByRole("list", { name: "Teams inside" })).toContainText("Refunds");
  await page.getByRole("button", { name: "Put inside another team" }).click();
  await dialog.getByRole("combobox", { name: "Outer team" }).fill("Ref");
  await page.getByRole("option", { name: "Refunds" }).click();
  await expect(dialog).toContainText("Payments cannot go inside Refunds, because Refunds is inside Payments.");
  await look(page);
  await dialog.getByRole("button", { name: "Close", exact: true }).last().click();

  await say(page, "Taken out again, it loses only what came from Payments.");
  await page.getByRole("list", { name: "Teams inside" }).getByRole("button", { name: "Take out of Payments" }).click();
  await expect(dialog.getByRole("region", { name: "team:strongroom" })).toContainText("Write, then No access");
  await dialog.getByLabel("Why").fill("On their own now");
  await dialog.getByRole("button", { name: "Take it out" }).click();
  await expect(page.getByRole("list", { name: "Access taken away" })).toContainText("On their own now");
  expect(await reads()).toBe(404);
  await theirs.close();
});

test("a limited token does only what it was made for, and the log shows who and through what", { tag: "@film" }, async ({ page, request }) => {
  await payments(Agent.owner(request));
  // The server judges its own steps with tickets. Without other scripts before this one there would be none.
  const done = (await Agent.owner(request).use("tickets_create", { team: "payments", title: "Count the coins", unrelated: true })).id as string;
  await Agent.owner(request).use("tickets_claim", { ticket: done });
  await signIn(page);
  const me = await Agent.owner(request).use("access_me", {});
  await open(page, `members/m/${me.id}`);
  await say(page, "Sam makes a token for a script. It can read tickets, in one team, for a week.");
  await page.getByRole("button", { name: "Create access token" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Name").fill("Weekly report");
  await dialog.getByLabel("At most").selectOption("read");
  await dialog.getByLabel("Only in").selectOption("Payments");
  await dialog.getByLabel("Only these operations").fill("tickets.*");
  await dialog.getByLabel("Works for").selectOption("7");
  await dialog.getByRole("button", { name: "Create access token" }).click();
  const shown = page.getByRole("alertdialog", { name: "Your access token" });
  const secret = (await shown.locator("code").first().textContent()) ?? "";
  await say(page, "It is shown once. Plumbline keeps only its fingerprint.");
  await page.keyboard.press("Escape");
  const row = page.getByRole("list", { name: "Access tokens" }).locator(".row").filter({ hasText: "Weekly report" });
  await expect(row).toContainText("Never used");

  const ask = (op: string, data: object) => request.post(`/api/v1/${org}/${op}`, { headers: { authorization: `Bearer ${secret}` }, data });
  expect((await ask("tickets.ready", { team: "payments" })).status()).toBe(200);
  expect((await ask("tickets.claim_next", { team: "payments" })).status()).toBe(403);
  expect((await ask("access.members", {})).status()).toBe(403);
  await page.reload();
  await expect(row).toContainText("Last used");
  await page.screenshot({ path: "../evidence-out/members-tokens.png" });
  await say(page, "The script has used it. Revoking it works from the next request on.");
  await row.getByRole("button", { name: "Revoke" }).click();
  await page.getByRole("alertdialog").getByRole("button", { name: "Revoke" }).click();
  await expect(row).toHaveCount(0);
  expect((await ask("tickets.ready", { team: "payments" })).status()).toBe(401);

  await goTo(page, "Organization");
  await page.getByRole("link", { name: "Audit log" }).click();
  await expect(page.getByText("Unaltered")).toBeVisible();
  // Sam did this in person, and the scripts before through a token, which has a name.
  await expect(page.locator(".audit-entry").first()).not.toContainText("Through");
  await expect(page.locator(".audit-entry").filter({ hasText: "Through Scripts" }).first()).toBeVisible();
  // The server reads its log ten seconds after the fact.
  await expect(async () => {
    await page.reload();
    await expect(page.getByText("Plumbline kept its own rules")).toBeVisible({ timeout: 2000 });
  }).toPass({ timeout: 40_000 });
  await expect(page.getByText("broke its own rules")).toHaveCount(0);
  await say(page, "The audit log says who did what, to what, and through which program. No entry can be changed without it showing.");
  await page.getByLabel("What happened").selectOption("token.revoked");
  await expect(page.locator(".audit-entry").first()).toContainText("Revoke access token");
  await expect(page.locator(".audit-entry").filter({ hasText: "Create access token" })).toHaveCount(0);
  await page.getByLabel("What happened").selectOption("");
  await page.screenshot({ path: "../evidence-out/members-audit.png" });
  const download = page.waitForEvent("download");
  await page.getByRole("button", { name: "Download" }).click();
  expect((await download).suggestedFilename()).toBe(`${org}-audit.jsonl`);
});

test("an invitation by link works once, for a guest of one team", async ({ page, browser, request }) => {
  await payments(Agent.owner(request));
  await signIn(page);
  await open(page, "members/invitations");
  await page.getByRole("button", { name: "Invite someone" }).click();
  await page.getByLabel("A link you pass on").check();
  await page.getByLabel("Role").selectOption("guest");
  await page.getByLabel("Team", { exact: true }).selectOption("payments");
  await page.getByRole("button", { name: "Create link" }).click();
  const link = (await page.getByRole("dialog").locator("code").textContent()) ?? "";
  expect(link).toMatch(new RegExp(`/join/${org}#[0-9a-f]{64}$`));
  await page.keyboard.press("Escape");
  await expect(page.locator(".row").filter({ hasText: "Whoever has the link" })).toBeVisible();

  const { Keys, signUp } = await import("./person");
  const theirs = await browser.newContext();
  const guest = await theirs.newPage();
  await Keys.on(guest);
  await guest.goto(link);
  await signUp(guest, "Gus Brandt", "gus@example.com");
  await expect(guest).toHaveURL(new RegExp(`/${org}/`));
  await guest.goto(`/${org}/members/teams`);
  await expect(guest.locator(".row")).toHaveCount(1);
  await expect(guest.locator(".row")).toContainText("Payments");
  await expect(page.locator(".row").filter({ hasText: "Whoever has the link" })).toHaveCount(0);
  await theirs.close();
});

test("what a program did for a person says so, and what the person did does not", async ({ page, request }) => {
  const { Keys, signUp } = await import("./person");
  await Keys.on(page);
  await page.goto("/");
  await signUp(page, "Ida Holm", "ida@example.com");
  await page.getByRole("textbox", { name: "Name", exact: true }).fill("Quiet Works");
  await page.getByRole("button", { name: "Create organization" }).click();
  await expect(page.getByRole("navigation", { name: "Main screens" }).first()).toBeVisible();
  await page.goto("/quiet-works/tickets");
  await page.getByRole("button", { name: "Create the Core team" }).click();
  await page.getByRole("button", { name: "New ticket" }).click();
  await page.getByRole("textbox", { name: "Title" }).fill("Order paper");
  await page.getByRole("button", { name: "Create ticket" }).click();
  await expect(page.getByRole("heading", { name: "Order paper" })).toBeVisible();
  const ticket = page.url().split("/").pop();

  // Her token, held by a script.
  const secret = randomBytes(32).toString("hex");
  const hash = createHash("sha256").update(secret).digest("hex");
  expect((await page.request.post("/api/v1/quiet-works/access.add_token", { data: { name: "Stock script", hash } })).ok()).toBe(true);
  const data = { ticket, title: "Order paper, A4" };
  expect((await request.post("/api/v1/quiet-works/tickets.update", { headers: { authorization: `Bearer ${secret}` }, data })).ok()).toBe(true);

  const line = (what: string) => page.getByRole("listitem").filter({ hasText: what });
  await expect(line("edited the")).toContainText("Ida Holm");
  await expect(line("edited the")).toContainText("Through Stock script");
  await expect(line("added it")).toContainText("Ida Holm");
  await expect(line("added it")).not.toContainText("Through");
  const added = page.locator("dl > *").filter({ hasText: "Added by" });
  await expect(added).toContainText("Ida Holm");
  await expect(added).not.toContainText("Through");

  // What it writes, too.
  const program = async (op: string, data: object) => {
    const r = await request.post(`/api/v1/quiet-works/${op}`, { headers: { authorization: `Bearer ${secret}` }, data });
    expect(r.ok(), await r.text()).toBe(true);
    return (await r.json()).output;
  };
  const { hold } = await program("tickets.claim", { ticket });
  await program("tickets.note", { ticket, epoch: hold.epoch, progress: "Asked two shops." });
  await expect(page.locator("section").filter({ has: page.getByText("Asked two shops.") })).toContainText("Through Stock script");
  const made = await program("tickets.create", { team: "core", title: "Order ink", unrelated: true });
  await page.goto(`/quiet-works/at/ticket:${made.id}`);
  await expect(added).toContainText("Through Stock script");

  // An agent never stands alone: who answers for it is beside its name.
  const bot = await page.request.post("/api/v1/quiet-works/access.add_member", { data: { name: "Milo", kind: "agent" } });
  const { id } = (await bot.json()).output;
  const give = { place: "team:core", to: { member: id }, level: "write" };
  expect((await page.request.post("/api/v1/quiet-works/access.give", { data: give })).ok()).toBe(true);
  const key = randomBytes(32).toString("hex");
  const its = { name: "Milo", member: id, hash: createHash("sha256").update(key).digest("hex") };
  const token = await page.request.post("/api/v1/quiet-works/access.add_token", { data: its });
  expect(token.ok(), await token.text()).toBe(true);
  const work = await request.post("/api/v1/quiet-works/tickets.create", { headers: { authorization: `Bearer ${key}` }, data: { team: "core", title: "Sort shelves", unrelated: true } });
  await page.goto(`/quiet-works/at/ticket:${(await work.json()).output.id}`);
  await expect(added).toContainText("Agent for Ida Holm");
  await expect(added).not.toContainText("Through");
  await page.screenshot({ path: "../evidence-out/members-behind.png" });

  // The same in chat, on a decision, and where only a name is written.
  const milo = async (op: string, data: object) => {
    const r = await request.post(`/api/v1/quiet-works/${op}`, { headers: { authorization: `Bearer ${key}` }, data });
    expect(r.ok(), await r.text()).toBe(true);
    return (await r.json()).output;
  };
  const about = `ticket:${made.id}`;
  await program("chat.post", { conversation: about, text: "The black one is sold out." });
  await milo("chat.post", { conversation: about, text: "The blue one is not." });
  const options = [{ label: "Blue" }, { label: "Wait" }];
  await program("decisions.ask", { conversation: about, question: "Which ink?", options });
  await page.goto(`/quiet-works/at/${about}`);
  const said = (text: string) => page.locator(".message").filter({ hasText: text });
  await expect(said("The black one is sold out.")).toContainText("Stock script");
  await expect(said("The blue one is not.")).toContainText("Agent");
  await expect(said("Which ink?")).toContainText("Stock script");
  await milo("tickets.claim", { ticket: (await milo("tickets.create", { team: "core", title: "Count shelves", unrelated: true })).id });
  await page.goto("/quiet-works/tickets/core/views?show=board&group=assignee");
  await expect(page.getByRole("region", { name: "Board" })).toContainText("Milo (agent)");
});

test("whoever manages access confirms or ends it in a review, and an auditor gets all of it", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  await signIn(page);
  await boss.use("access_create_team", { name: "Records", handle: "records", visibility: "private" });
  const guest = await boss.use("access_add_member", { name: "Old contractor", kind: "person", role: "guest" });
  await boss.use("access_give", { place: "team:records", to: { member: guest.id }, level: "read" });

  await say(page, "Who still has access, and does anyone use it? A review asks whoever manages it.");
  await open(page, "organization/reviews");
  await page.getByRole("button", { name: "Change" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("How often").selectOption("90");
  await dialog.getByLabel("What nobody confirms in time ends").check();
  await dialog.getByLabel("Why").fill("Our auditor asks for it every quarter");
  await look(page);
  await dialog.getByRole("button", { name: "Save" }).click();

  await say(page, "The first one starts at once, and the next in 90 days, by itself.");
  await expect(page.getByText("Our auditor asks for it every quarter")).toBeVisible();
  await page.getByRole("list", { name: "Reviews" }).getByRole("link").first().click();
  const entry = (name: string) => page.getByRole("list", { name: "What is reviewed" }).getByRole("listitem").filter({ hasText: name });

  await say(page, "What nobody uses comes first, with who added it and what it reaches.");
  await page.getByRole("button", { name: "Everything" }).click();
  await expect(entry("Old contractor").first()).toContainText("Not used");
  await expect(entry("Old contractor").first()).toContainText("Records");
  await page.screenshot({ path: "../evidence-out/access-review.png" });
  await look(page);

  await say(page, "The contractor is long gone. Ending it takes effect at once.");
  await entry("Old contractor").first().getByRole("button", { name: /^End/ }).click();
  const sure = page.getByRole("alertdialog");
  await sure.getByLabel("Why").fill("The contract is over");
  await sure.getByRole("button", { name: "End", exact: true }).click();
  await expect(entry("Old contractor").first()).toContainText("The contract is over");
  const gone = (await boss.use("access_member", { member: guest.id })) as unknown as { member: { active: boolean } };
  expect(gone.member.active).toBe(false);

  await say(page, "An auditor gets every answer in one file: who, when, and why.");
  const [file] = await Promise.all([page.waitForEvent("download"), page.getByRole("button", { name: "Download for an auditor" }).click()]);
  const text = await (await file.createReadStream()).toArray();
  expect(Buffer.concat(text).toString()).toContain('"Old contractor"');
});

test("a team follows a group of the identity provider, and says so", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  await signIn(page);
  const secret = randomBytes(24).toString("hex");
  await inPerson(page, "access_set_provisioning", { hash: createHash("sha256").update(secret).digest("hex") });
  const scim = async (path: string, data: object) => {
    const r = await request.post(`/scim/${org}/${path}`, { data, headers: { authorization: `Bearer ${secret}` } });
    expect(r.status()).toBe(201);
    return (await r.json()) as { id: string };
  };
  const unique = randomBytes(3).toString("hex");
  const elif = await scim("Users", { userName: `elif.${unique}@example.com`, displayName: "Elif Kaya" });
  await scim("Groups", { displayName: "Wages Europe", members: [{ value: elif.id }] });
  const tom = await boss.use("access_add_member", { name: "Tom Reyes", kind: "person" });
  await boss.use("access_create_team", { name: "Wages", handle: "wages" });
  await boss.use("access_add_to_team", { team: "wages", member: tom.id });

  await say(page, "Who is in Wages is already decided somewhere else: a group in the identity provider.");
  await open(page, "members/t/wages");
  await page.getByRole("button", { name: "Follow a group" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("combobox", { name: "Group of the identity provider" }).fill("Wages");
  await page.getByRole("option", { name: /Wages Europe/ }).click();
  await say(page, "Before anything changes, it shows who joins, who leaves, and who gains and loses access.");
  await expect(dialog.getByRole("status")).toContainText("Join the team");
  await expect(dialog.getByRole("status")).toContainText("Elif Kaya");
  await expect(dialog.getByRole("status")).toContainText("Tom Reyes");
  await page.screenshot({ path: "../evidence-out/team-follows.png" });
  await look(page);
  await dialog.getByLabel("Why").fill("Wages keeps the list there");
  await dialog.getByRole("button", { name: "Follow it" }).click();

  await say(page, "From now on the provider keeps the list. Here, only agents are added.");
  await expect(page.getByText("The people in this team are those in the group Wages Europe")).toBeVisible();
  const list = page.getByRole("list", { name: "In the team" });
  await expect(list).toContainText("Elif Kaya");
  await expect(list).not.toContainText("Tom Reyes");
  await expect(page.getByLabel("Add an agent")).toBeVisible();
  await look(page);
});
