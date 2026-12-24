// What a team and a repository decide for themselves: how work moves, how changes go in, and how long
// things are kept.
import { randomBytes } from "node:crypto";
import { expect, look, say, test } from "./film";
import { member } from "./person";
import { Agent, asSam, open, org, signIn } from "./product";
import { Repository } from "./repository";

test("a team has its own statuses and types of tickets", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Hotel lobby", handle: "lobby" });
  await signIn(page, "tickets/lobby/workflow");
  const statuses = page.getByRole("heading", { name: "Statuses" });
  await expect(statuses).toBeVisible();
  await say(page, "The Hotel lobby works in its own way, so it sets up its own statuses.");
  await page.getByRole("button", { name: "Change statuses" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("button", { name: "Add a status" }).click();
  const last = dialog.getByRole("group").last();
  await last.getByRole("textbox").fill("With the guest");
  await last.getByLabel("Kind").selectOption({ label: "In review" });
  await say(page, "Each status belongs to a kind, so that reports, agents and the merge of a pull request know what it means.");
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(dialog).toBeHidden();
  await expect(page.locator("main")).toContainText("With the guest");

  await page.getByRole("button", { name: "Change types" }).click();
  await dialog.getByRole("button", { name: "Add a type" }).click();
  await dialog.getByRole("group").last().getByRole("textbox").fill("Guest request");
  await say(page, "And a type of ticket of its own.");
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(dialog).toBeHidden();
  await expect(page.locator("main")).toContainText("Guest request");

  await open(page, "tickets/lobby");
  await page.getByRole("button", { name: "New ticket" }).click();
  await dialog.getByRole("textbox", { name: "Title" }).fill("A second pillow for room 12");
  await dialog.getByLabel("Type").selectOption({ label: "Guest request" });
  await dialog.getByRole("button", { name: "Create ticket" }).click();
  await expect(page.getByRole("heading", { name: "A second pillow for room 12" })).toBeVisible();
  const details = page.getByRole("complementary", { name: "Details" });
  await details.getByRole("button", { name: "Not started" }).click();
  await page.getByRole("menuitem", { name: "With the guest" }).click();
  await expect(details.getByRole("button", { name: "With the guest" })).toBeVisible();
  await say(page, "A new ticket has the type, and moves to the status, that the team made.");

  // Every kind keeps a status, or nothing could be of that kind.
  await open(page, "tickets/lobby/workflow");
  await page.getByRole("button", { name: "Change statuses" }).click();
  const names = await dialog.getByRole("group").getByRole("textbox").evaluateAll((all) => all.map((x) => (x as HTMLInputElement).value));
  await dialog.getByRole("button", { name: `Remove status ${names.indexOf("Done") + 1}`, exact: true }).click();
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(dialog.getByRole("alert")).toBeVisible();
  await say(page, "The kinds themselves are fixed. Without a status for finished work, the change is refused, with the reason.");
});

test("a branch decides how changes go in, and how long things are kept is a setting", { tag: "@film" }, async ({ page, request, browser }) => {
  const boss = Agent.owner(request);
  const name = `rooms-${randomBytes(2).toString("hex")}`;
  const repo = await Repository.create(boss, name);
  repo.push("Start", { "rooms.txt": "1\n2\n3\n" });
  repo.git("checkout", "-q", "-b", "more-rooms");
  repo.push("Add room 4", { "rooms.txt": "1\n2\n3\n4\n" });
  repo.push("Add room 5", { "rooms.txt": "1\n2\n3\n4\n5\n" });
  const { pull } = await boss.use("pulls_create", { repo: repo.id, branch: "more-rooms", title: "Open rooms 4 and 5", description: "They are painted." });

  await signIn(page, `code/${name}/rules`);
  await page.getByRole("button", { name: "Add a rule" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("How pull requests go in").selectOption({ label: "One commit with everything" });
  await dialog.getByLabel("Why").fill("One line of history for each change is easier to read and to take back.");
  await say(page, "Sam sets how changes go into this branch: each pull request as one commit. The reason is shown to whoever it affects.");
  await dialog.locator("button[type=submit]").click();
  await expect(dialog).toBeHidden();
  await expect(page.getByText("How pull requests go in: One commit with everything.")).toBeVisible();

  await open(page, `pulls/${pull.id}`);
  await say(page, "This pull request has two commits.");
  await page.getByRole("button", { name: "Merge", exact: true }).click();
  await page.getByRole("alertdialog").getByRole("button", { name: "Merge", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Why it merged" })).toBeVisible();
  await open(page, `code/${name}/commits/`);
  await expect(page.locator("main")).toContainText("Open rooms 4 and 5");
  await expect(page.locator("main")).not.toContainText("Add room 5");
  repo.git("fetch", "-q", "origin", "main");
  expect(repo.git("rev-list", "--count", "origin/main")).toBe("2");
  expect(repo.git("rev-parse", "origin/main^{tree}")).toBe(repo.git("rev-parse", "HEAD^{tree}"));
  await say(page, "It went in as one, with exactly the contents that were tried.");

  await open(page, `evidence/r/${repo.id}/settings`);
  await page.getByLabel("Days to keep evidence").fill("90");
  await page.getByLabel("Why").fill("Recordings of what never merged only take space.");
  await say(page, "Evidence is kept for 90 days here. What justified a merge stays for as long as the repository does.");
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await expect(page.getByText("Settings saved")).toBeVisible();
  await page.reload();
  await expect(page.getByLabel("Days to keep evidence")).toHaveValue("90");
  await look(page);

  await open(page, "chat/settings");
  await page.getByRole("spinbutton", { name: "Direct messages" }).fill("365");
  await page.getByRole("button", { name: "Change how long" }).click();
  const sure = page.getByRole("alertdialog");
  await expect(sure).toContainText("Direct messages: 365 days.");
  await say(page, "Messages can have a limit too. Because older ones are gone for good, Plumbline says first what will happen.");
  await sure.getByRole("button", { name: "Change how long" }).click();
  await expect(page.getByText("Changed", { exact: true })).toBeVisible();

  // Someone else's message in a channel that Sam manages.
  const kim = await member(browser, "Kim");
  const channel = (await asSam(request, "chat_create_channel", { name: `lost-${randomBytes(2).toString("hex")}`, members: [kim.id] })).output.id;
  const theirs = await browser.newContext();
  await theirs.addCookies(kim.cookies);
  const said = await theirs.request.post(`/api/v1/${org}/chat.post`, { data: { conversation: `channel:${channel}`, text: "The code of the safe is 4711." } });
  expect(said.ok(), await said.text()).toBe(true);
  await theirs.close();
  await open(page, `chat/c/${channel}`);
  const message = page.locator(".message", { hasText: "The code of the safe" });
  await message.hover();
  await say(page, "Kim wrote something that should not be here. Sam manages the channel and can take it out.");
  await message.getByRole("button", { name: "More for this message" }).click();
  await page.getByRole("menuitem", { name: "Delete message" }).click();
  await sure.getByRole("button", { name: /Delete/ }).click();
  await expect(page.getByText("This message was removed by someone who manages this place.")).toBeVisible();
  await expect(page.getByText("The code of the safe")).toBeHidden();
  await say(page, "It is gone, and everyone can see that something was removed.");
});
