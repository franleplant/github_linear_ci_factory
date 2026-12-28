import { expect, look, say, test } from "./film";
import { Agent, open, signIn } from "./product";

const day = (ahead: number): string => new Date(Date.now() + ahead * 86_400_000).toISOString().slice(0, 10);

test("work is moved on a board, saved as a view, and drawn as a graph", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Shop", handle: "shop" }).catch(() => undefined);
  const lin = await Agent.join(request, "Noor", "shop");
  await lin.use("tickets_apply", {
    team: "shop",
    changes: [
      { create: { name: "prices", title: "Agree on prices", priority: 0, estimate: 2, due: day(5) } },
      { create: { name: "cart", title: "Build the cart", estimate: 5, blocked_by: ["$prices"], start: day(3), due: day(12) } },
      { create: { name: "pay", title: "Take payments", estimate: 8, blocked_by: ["$cart"] } },
      { create: { name: "mail", title: "Send receipts", blocked_by: ["$pay"], labels: ["mail"] } },
      { create: { name: "photos", title: "Take photos of everything", priority: 3, labels: ["pictures"] } },
      { create: { name: "terms", title: "Write the terms", blocked_by: ["$prices"], backlog: true } },
    ],
  });
  await signIn(page);
  await open(page, "tickets/shop/views");
  await say(page, "The shop team has planned its work. Here it is as a list.");
  await page.getByRole("button", { name: "Board" }).click();
  const column = (name: string) => page.locator(".column").filter({ has: page.getByRole("heading", { name, exact: true }) });
  await expect(column("Not started").getByRole("link", { name: "Take photos of everything" })).toBeVisible();
  await say(page, "The photos can wait. Sam drags them to the backlog, and they are there at once.");
  await page.locator(".card", { hasText: "Take photos" }).dragTo(column("Backlog"));
  await expect(column("Backlog").getByRole("link", { name: "Take photos of everything" })).toBeVisible();
  await say(page, "The same works from the menu on each card, without a mouse.");
  await page.getByRole("button", { name: "Move Write the terms" }).click();
  await page.getByRole("menuitem", { name: "Not started" }).click();
  await expect(column("Not started").getByRole("link", { name: "Write the terms" })).toBeVisible();
  await page.screenshot({ path: "../evidence-out/board.png", fullPage: true });

  await say(page, "Sam keeps this board for everyone in the team.");
  await page.getByRole("button", { name: "Save view" }).click();
  await page.getByRole("textbox", { name: "Name" }).fill("Our board");
  await page.getByRole("checkbox", { name: "Everyone in the team can use it" }).check();
  await page.getByRole("dialog").getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("navigation", { name: "Saved views" }).getByRole("link", { name: "Our board" })).toHaveAttribute("aria-current", "page");

  await page.getByRole("button", { name: "Graph" }).click();
  await say(page, "The graph shows what waits on what. The heavy line is the longest chain of work that is left.");
  await expect(page.getByRole("heading", { name: "The longest chain" })).toBeVisible();
  await expect(page.locator(".chain").getByRole("link")).toHaveText(["Agree on prices", "Build the cart", "Take payments", "Send receipts"]);
  await page.screenshot({ path: "../evidence-out/graph.png", fullPage: true });
  await look(page);
  await page.getByRole("button", { name: "Timeline" }).click();
  await say(page, "And on the timeline is what has dates.");
  await expect(page.getByRole("region", { name: "Tickets by date" }).getByRole("link", { name: "Build the cart" })).toBeVisible();
  await page.screenshot({ path: "../evidence-out/timeline.png", fullPage: true });
});

test("a refused move goes back where it was, and says why", async ({ page, request }) => {
  await signIn(page);
  await open(page, "tickets/shop/views?show=board");
  const lin = await Agent.join(request, "Ida", "shop");
  const { ticket } = await lin.use("tickets_claim_next", { team: "shop" });
  const card = page.locator(".card", { hasText: ticket.title });
  const doing = page.locator(".column").filter({ has: page.getByRole("heading", { name: "In progress" }) });
  await expect(doing.locator(card)).toBeVisible();
  await page.route("**/tickets.set_status", (route) => route.fulfill({ status: 409, json: { code: "conflict", message: "Someone holds it." } }));
  await page.getByRole("button", { name: `Move ${ticket.title}` }).click();
  await page.getByRole("menuitem", { name: "Backlog" }).click();
  await expect(page.getByText(`${ticket.title} was put back. Someone holds it.`)).toBeVisible();
  await expect(doing.locator(card)).toBeVisible();
});

test("a project shows how far it has come and what holds it up", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Core", handle: "core" }).catch(() => undefined);
  await signIn(page);
  await open(page, "plans");
  await say(page, "Several projects can serve one larger goal. Sam writes the goal down first.");
  await page.getByRole("button", { name: "New goal" }).click();
  await page.getByRole("textbox", { name: "Name" }).fill("Sell to everyone in Europe");
  await page.getByRole("combobox", { name: "Team that leads it" }).selectOption("Shop");
  await page.getByRole("button", { name: "Create goal" }).click();
  await expect(page.getByRole("link", { name: "Sell to everyone in Europe" })).toBeVisible();

  await say(page, "Then a project for it, with a target and a milestone.");
  await page.getByRole("button", { name: /^New project/ }).click();
  await page.getByRole("textbox", { name: "Name", exact: true }).fill("Open the shop");
  await page.getByRole("textbox", { name: "Goal" }).fill("Anyone can buy something and get it within a week.");
  await page.getByRole("combobox", { name: "Teams" }).press("ArrowDown");
  await page.getByRole("option", { name: "Shop", exact: true }).click();
  await page.getByLabel("Target date").fill(day(40));
  await page.getByRole("combobox", { name: "Part of the goal" }).selectOption("Sell to everyone in Europe");
  await page.getByRole("button", { name: "Add a milestone" }).click();
  await page.getByRole("textbox", { name: "Milestone 1" }).fill("First order");
  await page.getByRole("button", { name: "Create project" }).click();
  await expect(page.getByRole("heading", { name: "Open the shop", level: 1 })).toBeVisible();
  const project = page.url().split("/").pop() ?? "";

  const all = await boss.use("tickets_list", { team: "shop" });
  await say(page, "The team's tickets become a part of it. Progress and delays follow from them by themselves.");
  for (const x of all.items) await boss.use("tickets_update", { ticket: x.id, project });
  await expect(page.getByText(/of 6 tickets done/)).toBeVisible();
  await expect(page.getByRole("heading", { name: "Most likely to delay it" })).toBeVisible();
  await look(page);
  const photos = all.items.find((x: { title: string }) => x.title.startsWith("Take photos"));
  await boss.use("tickets_update", { ticket: photos.id, criteria: ["Every product has a photo"] });
  await boss.use("tickets_finish", { ticket: photos.id, anyway: "Good enough for now" });
  await say(page, "A ticket was marked done, but nothing shows that it is. So it does not count as progress, and the page says so.");
  await expect(page.getByText("Marked done without the evidence")).toBeVisible();
  await expect(page.getByText("0 percent of the work can be shown to be done")).toBeVisible();

  await page.locator(".fact-list").getByRole("button", { name: "Planned" }).click();
  await page.getByRole("menuitem", { name: "Active" }).click();
  await say(page, "Sam tells everyone what the numbers do not say.");
  await page.getByRole("button", { name: "Post update" }).click();
  await page.getByRole("combobox", { name: "How is it going" }).selectOption("At risk");
  await page.getByRole("textbox", { name: "What to know" }).fill("We wait for the bank. It promised an answer by Friday.");
  await page.getByRole("button", { name: "Post", exact: true }).click();
  await expect(page.getByText("We wait for the bank.")).toBeVisible();
  await page.screenshot({ path: "../evidence-out/project.png", fullPage: true });
  await boss.use("projects_create", { name: "Ship to Norway", teams: ["shop"], after: [project], start: day(45), target: day(90) });
  await open(page, "plans");
  await say(page, "The roadmap has every goal, its projects, and what each has to come after.");
  await expect(page.getByText("After Open the shop")).toBeVisible();
  await page.screenshot({ path: "../evidence-out/roadmap.png", fullPage: true });
});

test("a team plans its work into cycles", { tag: "@film" }, async ({ page }) => {
  await signIn(page);
  await open(page, "plans/cycles/shop");
  await say(page, "The shop team wants to plan two weeks at a time.");
  await page.getByRole("button", { name: "Set up cycles" }).last().click();
  await page.getByLabel("How much fits").fill("10");
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("link", { name: "Cycle 4" })).toBeVisible();
  await say(page, "The current cycle and the next three are there. Tickets are planned into them on a board.");
  await open(page, "tickets/shop/views?show=board&group=cycle");
  const cart = page.locator(".card", { hasText: "Build the cart" });
  await expect(cart).toBeVisible();
  await cart.getByRole("link").click();
  await page.locator(".fact-list > div", { hasText: "Cycle" }).getByRole("button").click();
  await page.getByRole("menuitem", { name: "Cycle 1" }).click();
  await expect(page.locator(".fact-list")).toContainText("Cycle 1");
  await open(page, "plans/c/shop-1");
  await expect(page.getByRole("link", { name: /Build the cart/ })).toBeVisible();
  await say(page, "What is not finished when it ends goes on to the next one, and the ticket shows how often that happened.");
});

test("everything common on a ticket is done from the keyboard, or found in the command menu", async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("projects_create", { name: "Autumn sale", teams: ["shop"] });
  const one = await boss.use("tickets_create", { team: "shop", title: "Paint the window", unrelated: true });
  await boss.use("tickets_create", { team: "shop", title: "Buy the paint", unrelated: true });
  await signIn(page);
  await open(page, `tickets/t/${one.id}`);
  await expect(page.getByRole("heading", { name: "Paint the window" })).toBeVisible();
  const pick = async (keys: string[], menu: string, choice: string) => {
    for (const k of keys) await page.keyboard.press(k);
    await expect(page.getByRole("menu", { name: menu })).toBeVisible();
    // Typing in a menu goes to the choice that starts with it.
    await page.keyboard.type(choice);
    await page.keyboard.press("Enter");
    await expect(page.getByRole("menu")).toHaveCount(0);
  };
  await pick(["p"], "Change priority", "Urgent");
  await pick(["a"], "Change assignee", "Sam");
  await pick(["s"], "Change status", "In progress");
  await pick(["t", "p"], "Change project", "Autumn");
  const facts = page.locator("dl", { hasText: "Assignee" }).first();
  for (const now of ["Urgent", "Sam", "In progress", "Autumn sale"]) await expect(facts).toContainText(now);
  await expect.poll(async () => (await boss.use("tickets_get", { ticket: one.id })).ticket).toMatchObject({ priority: 0, category: "in_progress" });

  await page.keyboard.press("l");
  await page.keyboard.press("Tab");
  await page.keyboard.type("Buy");
  await page.getByRole("option", { name: /Buy the paint/ }).waitFor();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("region", { name: "Waits on" }).or(page.locator("section", { hasText: "Waits on" })).first()).toContainText("Buy the paint");

  const menu = async (words: string) => {
    await page.keyboard.press("Control+k");
    await page.getByRole("combobox", { name: "Find, do or ask" }).fill(words);
    await page.keyboard.press("Enter");
  };
  await menu("change priority");
  await expect(page.getByRole("menu", { name: "Change priority" })).toBeVisible();
  await page.keyboard.press("Escape");
  await menu("cancel ticket");
  await expect(page.getByRole("dialog", { name: "Cancel ticket" })).toContainText("Why it is not needed");
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await page.keyboard.press("?");
  for (const what of ["Edit", "Change status", "Change priority", "Change project", "Add a link", "Copy link"]) await expect(page.getByRole("dialog", { name: "Keyboard shortcuts" }).getByText(what, { exact: true })).toBeVisible();
});

test("a goal says by itself that it moves, waits for a person, or is not what was said about it", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Seaport", handle: "seaport" });
  const goal = await boss.use("initiatives_create", { name: "Ship by sea", goal: "Heavy orders go by ship.", teams: ["seaport"] });
  const { id: project } = await boss.use("projects_create", { name: "Book a container", teams: ["seaport"], initiative: goal.id, state: "active" });
  const make = (title: string) => boss.use("tickets_create", { team: "seaport", title, project, unrelated: true });
  const [rates, crates] = [await make("Compare the rates of three lines"), await make("Build the crates")];
  await boss.use("projects_post_update", { project, health: "on_track", text: "We will be loading by spring." });
  await signIn(page);
  await open(page, `plans/p/${project}`);
  const state = page.locator(".object > header");
  const stands = page.locator("section").filter({ has: page.getByRole("heading", { name: "Where it stands" }) });
  await expect(state).toContainText("Not begun");
  await expect(stands).toContainText("Nobody works on it now.");
  await say(page, "Someone said that this project is on track. Plumbline shows that as theirs, and says itself how it stands: nobody has begun.");

  const agent = await Agent.join(request, "Marin", "seaport");
  await agent.use("tickets_claim", { ticket: rates.id });
  await expect(state).toContainText("Moving");
  await expect(stands).toContainText("Marin");
  await say(page, "Marin, an agent, takes a ticket. The project moves, and shows who works on it.");
  const asked = await agent.use("decisions_ask", {
    conversation: `ticket:${rates.id}`,
    question: "The cheapest line takes three weeks longer. Is that fine?",
    options: [{ label: "Yes, take it" }, { label: "No, be fast" }],
    about: [`ticket:${rates.id}`],
  });
  await expect(state).toContainText("Waits for a person");
  await expect(stands.getByRole("link", { name: /The cheapest line/ })).toBeVisible();
  await say(page, "Now Marin needs an answer to go on. The project says that it waits for a person, and for what.");
  await page.screenshot({ path: "../evidence-out/goal-waits.png", fullPage: true });

  await open(page, `plans/i/${goal.id}`);
  await expect(state).toContainText("Waits for a person");
  await say(page, "So does the larger goal that the project serves.");
  await boss.use("decisions_answer", { decision: asked.id, option: 0 });
  await expect(state).toContainText("Moving");

  const pause = await boss.use("fleet_steer", { of: `project:${project}`, kind: "pause", why: "The lines change their rates on Monday." });
  await expect(state).toContainText("Paused");
  await say(page, "Someone pauses the work of all agents on the project. It no longer says that it moves.");
  await boss.use("fleet_resume", { steering: pause.steering.id });
  await expect(state).toContainText("Moving");

  await say(page, "Someone marks the project as done, although two tickets are left.");
  await boss.use("projects_edit", { project, state: "done" });
  await open(page, `plans/p/${project}`);
  await expect(stands).toContainText("Marked as over, but work is left");
  await say(page, "The page says at once that the record disagrees, and who marked it.");
  await expect(page.locator(".fact-list")).toContainText("Set by");
  await page.screenshot({ path: "../evidence-out/goal-doubted.png", fullPage: true });
  await boss.use("projects_edit", { project, state: "active" });
  await boss.use("tickets_cancel", { ticket: crates.id, reason: "The line has its own." });
  await open(page, "plans");
  await expect(page.getByRole("link", { name: "Ship by sea" })).toBeVisible();
  await page.screenshot({ path: "../evidence-out/goal-roadmap.png", fullPage: true });
});

test("a person changes a goal after seeing what it means for each ticket", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Canal", handle: "canal" });
  const { id: project } = await boss.use("projects_create", { name: "Barges to the coast", teams: ["canal"], goal: "Orders reach the whole coast by barge.", state: "active" });
  const make = (title: string) => boss.use("tickets_create", { team: "canal", title, project, unrelated: true });
  const [north, south, locks] = [await make("Find a berth in the north"), await make("Find a berth in the south"), await make("Book the locks")];
  const agent = await Agent.join(request, "Tiller", "canal");
  await agent.use("tickets_claim", { ticket: north.id });
  await signIn(page);
  await open(page, `plans/p/${project}`);
  await say(page, "This project ships along the whole coast. An agent already looks for a berth in the north. Then the plan changes.");
  await page.getByRole("button", { name: "Change direction" }).click();
  const form = page.getByRole("dialog", { name: "Change direction" });
  await form.getByLabel("What the goal becomes").fill("Orders reach the south coast by barge.");
  await form.getByLabel("Why").fill("The northern port closes in spring.");
  await say(page, "The new goal and the reason go in one place, in plain words.");
  await form.getByRole("button", { name: "See what it means" }).click();

  await expect(page.getByRole("heading", { name: "Change the goal of Barges to the coast" })).toBeVisible();
  const line = (title: string) => page.locator(".ticket-fates > li").filter({ hasText: title });
  await expect(line("Find a berth in the north")).toContainText("Tiller");
  await expect(page.getByText("Nothing has changed yet")).toBeVisible();
  await say(page, "Nothing has changed yet. The page shows each ticket, who works on it, and what was spent.");
  const choose = async (title: string, what: string) => {
    await line(title).getByRole("button").click();
    await page.getByRole("menuitem", { name: new RegExp(`^${what}`) }).click();
  };
  await choose("Find a berth in the north", "Cancelled");
  await expect(line("Find a berth in the north")).toContainText("Cancelled");
  await choose("Book the locks", "Asks for something else");
  const words = page.getByRole("dialog", { name: "Change what the ticket asks for" });
  await words.getByLabel("Title").fill("Book the locks to the south");
  await words.getByRole("button", { name: "Use this" }).click();
  await expect(line("Book the locks")).toContainText("becomes “Book the locks to the south”");
  await page.getByRole("button", { name: "Add a ticket" }).click();
  const more = page.getByRole("dialog", { name: "Add a ticket" });
  await more.getByLabel("Title").fill("Tell customers in the north");
  await more.getByRole("button", { name: "Add", exact: true }).click();
  await expect(line("Tell customers in the north")).toBeVisible();
  await say(page, "The northern berth is not needed. The locks change, the south stays, and one ticket is new.");
  await page.screenshot({ path: "../evidence-out/direction-before.png", fullPage: true });

  await agent.use("tickets_claim", { ticket: south.id });
  await expect(line("Find a berth in the south")).toContainText("Changed since you opened this");
  await say(page, "Meanwhile the agent takes another ticket. The page marks it, so nobody agrees to something they have not seen.");
  await page.getByRole("button", { name: "Agree", exact: true }).click();
  await expect(line("Find a berth in the north")).toContainText("Was cancelled");
  await expect(line("Tell customers in the north")).toBeVisible();
  await expect(page.locator(".object header").first()).toContainText("Done");
  await say(page, "Agreed. Everything happens at once, and the agent is told what changed and why.");
  await page.screenshot({ path: "../evidence-out/direction-after.png", fullPage: true });
  expect((await boss.use("tickets_get", { ticket: north.id })).ticket.category).toBe("cancelled");
  expect((await boss.use("tickets_get", { ticket: locks.id })).ticket.title).toBe("Book the locks to the south");
  const told = JSON.stringify(await agent.use("inbox_list", {}));
  expect(told).toContain("This ticket was cancelled, because the direction of its project changed.");

  await open(page, `plans/p/${project}`);
  const versions = page.locator("details.folded").filter({ has: page.getByRole("heading", { name: "How the goal changed" }) });
  await expect(versions).toContainText("Orders reach the whole coast by barge.");
  await expect(versions).toContainText("Why: The northern port closes in spring.");
  await versions.scrollIntoViewIfNeeded();
  await say(page, "The project keeps the goal it had before, with who changed it and why.");
  await page.screenshot({ path: "../evidence-out/direction-goals.png", fullPage: true });
});
