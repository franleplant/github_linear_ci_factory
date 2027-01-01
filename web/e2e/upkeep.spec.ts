// Keeping a team's list in order: what comes from outside, targets, repeating work, changes to
// many tickets, and what past weeks say.
import { mail } from "./person";
import { Agent, open, signIn } from "./product";
import { expect, look, say, test } from "./film";

test("someone outside sends a ticket, and the team answers them", { tag: "@film" }, async ({ page, request, browser }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Help", handle: "help" }).catch(() => undefined);
  const known = await boss.use("tickets_create", { team: "help", title: "Printing invoices fails on large paper", labels: ["printing"], priority: 1, unrelated: true });
  const other = await boss.use("tickets_create", { team: "help", title: "Printing invoices cuts off the last line", labels: ["printing"], priority: 1, unrelated: true });
  await signIn(page);
  await open(page, "tickets/help/workflow");
  await say(page, "The help team opens a form that anyone can use, without an account.");
  await page.getByRole("button", { name: "Change public form" }).click();
  await page.getByRole("checkbox", { name: /Anyone can send/ }).check();
  await page.getByRole("textbox", { name: "Introduction" }).fill("Tell us what does not work. We answer within a day.");
  await page.getByRole("button", { name: "Save" }).click();
  const address = page.getByRole("link", { name: /send\/help/ });
  await expect(address).toBeVisible();

  const sentTo = await address.getAttribute("href");
  // Someone who was never signed in here, on a computer of their own.
  const stranger = await browser.newContext();
  const away = await stranger.newPage();
  await away.goto(new URL(sentTo ?? "", page.url()).href);
  await expect(away.getByRole("heading", { name: "Write to Help" })).toBeVisible();
  await away.close();

  await say(page, "This is what a customer sees at that address.");
  await address.click();
  await page.getByRole("textbox", { name: "What is it about" }).fill("Printing invoices fails on small paper");
  await page.getByRole("textbox", { name: "Tell us more" }).fill("Since this morning. The page stays empty.");
  await page.getByRole("textbox", { name: "Email address" }).fill("ann@example.com");
  await page.getByRole("button", { name: "Send" }).click();
  await expect(page.getByText("Received. The team has not decided on it yet.")).toBeVisible();
  await say(page, "The address of this page is theirs alone. It shows how their message stands.");
  const theirs = page.url();
  expect(theirs).toMatch(/#[0-9a-f]{40}$/);

  await open(page, "tickets/help/triage");
  await say(page, "For the team it waits in triage, beside what similar tickets suggest.");
  await expect(page.getByRole("heading", { name: "Probably the same as" })).toBeVisible();
  await expect(page.getByRole("link", { name: known.title }).first()).toBeVisible();
  await page.getByText("From 2 of 2 similar tickets").first().click();
  await expect(page.getByRole("link", { name: other.title }).first()).toBeVisible();
  await say(page, "Each suggestion names the tickets it comes from. Nothing is set until someone presses it.");
  await page.screenshot({ path: "../evidence-out/triage.png", fullPage: true });
  await page.getByRole("button", { name: "Set priority" }).click();
  await page.getByRole("button", { name: "Add label" }).click();
  await expect(page.getByRole("button", { name: "Add label" })).toHaveCount(0);
  await page.getByRole("article").getByRole("link", { name: "Printing invoices fails on small paper" }).click();
  await say(page, "The team can ask back, without showing anything else of the ticket.");
  await page.getByRole("textbox", { name: "Message to them" }).fill("Which printer do you use?");
  await page.getByRole("button", { name: "Tell them" }).click();
  await expect(page.locator(".exchange")).toContainText("Which printer do you use?");
  await open(page, "tickets/help/triage");
  await page.getByRole("button", { name: "Accept", exact: true }).click();
  await expect(page.getByText("Nothing to decide")).toBeVisible();

  // Both reach them by email as well.
  expect((await mail("ann@example.com", /^Help answered: Printing invoices/)).body).toContain("Which printer do you use?");
  expect((await mail("ann@example.com", /^Help has news about: Printing invoices/)).body).toContain("was accepted");
  await page.goto(theirs);
  await say(page, "The customer got an email about each. On their page is the question, and the decision.");
  await expect(page.getByText("Planned. It will be done, and nobody has begun yet.")).toBeVisible();
  await page.getByRole("textbox", { name: "Add something" }).fill("The small one at the counter.");
  await page.getByRole("button", { name: "Send" }).click();
  await expect(page.locator(".exchange")).toContainText("The small one at the counter.");
  await page.screenshot({ path: "../evidence-out/from-outside.png", fullPage: true });
  await stranger.close();
});

test("tickets repeat on their days, and are flagged before they are late", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Help", handle: "help" }).catch(() => undefined);
  await boss.use("tickets_create", { team: "help", title: "The door does not open", type: "bug", priority: 0, unrelated: true });
  await signIn(page);
  await open(page, "tickets/help/repeating");
  await say(page, "Work that comes back can create its own ticket.");
  await page.getByRole("button", { name: /^Repeat a ticket/ }).click();
  await page.getByRole("textbox", { name: "Title" }).fill("Check that the backups can be restored");
  // On one of its own days it creates a ticket at once, so these are days that are not near.
  const week = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
  const today = (new Date().getUTCDay() + 6) % 7;
  const on = week.filter((_, i) => [2, 5].includes((i - today + 7) % 7));
  for (const day of week) await page.getByRole("checkbox", { name: day }).setChecked(on.includes(day));
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByText(`Every week on ${on.join(" and ")}`)).toBeVisible();
  await say(page, "It says when the next one comes, and waits while the last one is open.");
  await page.screenshot({ path: "../evidence-out/repeating.png", fullPage: true });
  await page.getByRole("button", { name: "Pause" }).click();
  await expect(page.getByText("Paused")).toBeVisible();
  await page.getByRole("button", { name: "Continue" }).click();
  await expect(page.getByText(/next on/)).toBeVisible();
  await page.getByRole("link", { name: "Check that the backups can be restored" }).click();
  await expect(page.getByRole("heading", { name: "Tickets it created" })).toBeVisible();
  await expect(page.getByText("None yet.")).toBeVisible();

  await open(page, "tickets/help/workflow");
  await say(page, "The team also promises how soon it answers.");
  await page.getByRole("button", { name: "Change targets" }).click();
  await page.getByRole("button", { name: "Add a target" }).click();
  await page.getByRole("textbox", { name: "Target 1" }).fill("Urgent bugs");
  await page.getByRole("combobox", { name: "Type" }).selectOption("Bug");
  await page.getByRole("spinbutton", { name: "Hours to answer" }).fill("1");
  await page.getByRole("spinbutton", { name: "Hours to finish" }).fill("24");
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByText("answered in 1 hour and finished in 24 hours")).toBeVisible();
  await page.screenshot({ path: "../evidence-out/workflow.png", fullPage: true });
  await open(page, "tickets/help");
  await page.getByRole("link", { name: "The door does not open" }).first().click();
  await say(page, "An urgent bug now shows what was promised about it. It is flagged on the team's list before the time is over.");
  await expect(page.locator(".facts, dl").filter({ hasText: "Answer" }).first()).toContainText("due");
  await look(page);
});

test("many tickets are changed at once, from the keyboard", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Garden", handle: "garden" }).catch(() => undefined);
  for (const title of ["Water the plants", "Cut the hedge", "Paint the fence", "Plant the bulbs"]) await boss.use("tickets_create", { team: "garden", title, unrelated: true });
  await signIn(page);
  await open(page, "tickets/garden/open");
  await expect(page.getByRole("link", { name: "Water the plants" })).toBeVisible();
  await say(page, "J and K move through the list. X chooses the ticket you are on.");
  for (const key of ["j", "x", "j", "x", "j", "x"]) await page.keyboard.press(key);
  const bar = page.getByRole("region", { name: "Chosen tickets" });
  await expect(bar).toContainText("3 chosen");
  await say(page, "What is chosen changes together. Either all of it changes or none does.");
  await page.screenshot({ path: "../evidence-out/chosen.png" });
  await bar.getByRole("button", { name: "Priority" }).click();
  await page.getByRole("menuitem", { name: "High" }).click();
  await expect(page.getByText("3 tickets changed")).toBeVisible();
  await expect(page.getByRole("img", { name: "Priority: High", exact: true })).toHaveCount(3);
  await say(page, "The choice stays for the next change. Escape lets go of it.");
  await expect(bar).toContainText("3 chosen");
  // While the menu still closes, Escape is for the menu.
  await expect(page.getByRole("menu")).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(bar).toHaveCount(0);

  // One that cannot change keeps all of them as they are, and the choice is still there.
  const x = (await boss.use("tickets_list", { team: "garden" })).items;
  await page.getByRole("checkbox", { name: `Choose ${x[0].title}` }).check();
  await page.getByRole("checkbox", { name: `Choose ${x[1].title}` }).check();
  await page.route("**/tickets.apply", (route) => route.fulfill({ status: 409, json: { code: "conflict", message: "Change 2: someone else holds it." } }));
  await bar.getByRole("button", { name: "Priority" }).click();
  await page.getByRole("menuitem", { name: "Low", exact: true }).click();
  await expect(page.getByText("Change 2: someone else holds it.")).toBeVisible();
  await expect(bar).toContainText("2 chosen");
});

test("an edit shows at once, and is taken back with the reason when it is refused", async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Garden", handle: "garden" }).catch(() => undefined);
  const x = await boss.use("tickets_create", { team: "garden", title: "Sweep the path", unrelated: true });
  await signIn(page);
  await open(page, `tickets/t/${x.id}`);
  let answer: () => void = () => undefined;
  const asked = new Promise<void>((go) => (answer = go));
  await page.route("**/tickets.update", async (route) => {
    await asked;
    await route.fulfill({ status: 409, json: { code: "conflict", message: "Not while it is raining." } });
  });
  await page.getByRole("button", { name: "Normal" }).click();
  await page.getByRole("menuitem", { name: "Urgent" }).click();
  // The server has not said anything yet.
  await expect(page.getByRole("button", { name: "Urgent", exact: true })).toBeVisible();
  answer();
  await expect(page.getByText("Not while it is raining.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Normal" })).toBeVisible();
});

test("every number of a report opens the tickets it counts", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  // A team of its own, because the numbers count what every script finished in it.
  await boss.use("access_create_team", { name: "Allotment", handle: "allotment" }).catch(() => undefined);
  const rake = await boss.use("tickets_create", { team: "allotment", title: "Rake the leaves", estimate: 3, unrelated: true });
  await boss.use("tickets_create", { team: "allotment", title: "Mend the gate", unrelated: true });
  await boss.use("tickets_set_status", { ticket: rake.id, status: "in_progress" });
  await boss.use("tickets_finish", { ticket: rake.id, anyway: "The garden is clean" });
  const robot = await Agent.join(request, "Mower", "allotment");
  const lawn = await boss.use("tickets_create", { team: "allotment", title: "Mow the lawn", unrelated: true });
  const held = await robot.use("tickets_claim", { ticket: lawn.id });
  await robot.use("tickets_finish", { ticket: lawn.id, epoch: held.ticket?.hold?.epoch ?? held.hold?.epoch });
  await signIn(page);
  await open(page, "plans/insights/allotment");
  await say(page, "How the work goes, week by week. People and agents are told apart.");
  await page.getByRole("button", { name: /^Finished, week from .*People 1, Agents 1/ }).click();
  const behind = page.getByRole("region", { name: /^Finished, week/ });
  await expect(behind.getByRole("link", { name: "Rake the leaves" })).toBeVisible();
  await expect(behind.getByRole("link", { name: "Mow the lawn" })).toBeVisible();
  await say(page, "Every number opens the tickets behind it, so it can be checked.");
  await page.getByRole("button", { name: /^Less than a week/ }).click();
  await expect(page.getByRole("region", { name: "Open for: Less than a week" }).getByRole("link", { name: "Mend the gate" })).toBeVisible();
  await page.screenshot({ path: "../evidence-out/insights.png", fullPage: true });
});
