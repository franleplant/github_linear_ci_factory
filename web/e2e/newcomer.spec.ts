// Someone new in an organization, who may read and not yet write.
import { expect, test } from "./film";
import { Code, Machine } from "./machine";
import { Agent, asSam, joinAs, open, signIn } from "./product";

test("whoever may only read is not offered what would be refused, and is once they may", async ({ page, request }) => {
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { handle: "almanac", name: "Almanac" });
  await Agent.join(request, "Aaron the almanac agent", "almanac");
  const id = await joinAs(page, request, "Wilma");

  // Nothing waits for them, and the first page leads on.
  await open(page, "home");
  await expect(page.getByText(/^Welcome to /)).toBeVisible();
  await expect(page.getByText("You are in no team yet.")).toBeVisible();
  await page.screenshot({ path: "../evidence-out/newcomer-now.png" });
  await page.getByRole("link", { name: "See what agents do" }).click();
  await expect(page.getByRole("heading", { name: "Who works on what" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Stop all agents" })).toHaveCount(0);
  await open(page, "plans");
  await expect(page.getByRole("link", { name: "Roadmap" })).toBeVisible();
  await expect(page.getByRole("button", { name: /^New (project|initiative)/ })).toHaveCount(0);

  await owner.use("access_give", { place: "team:almanac", to: { member: id }, level: "write" });
  await page.reload();
  await page.getByRole("button", { name: /^New project/ }).click();
  const form = page.getByRole("dialog");
  // The one team they may write in is chosen already, and no other is offered.
  await expect(form.getByRole("button", { name: "Remove Almanac" })).toBeVisible();
  // People come before agents, whatever their names.
  const names = await form.getByLabel("Lead").locator("option").allTextContents();
  expect(names.indexOf("Wilma")).toBeGreaterThan(0);
  expect(names.indexOf("Wilma")).toBeLessThan(names.indexOf("Aaron the almanac agent"));

  // A guest sees who works in the team they were invited to, and no error.
  const guest = await owner.use("access_set_role", { member: id, role: "guest" });
  expect(guest).toBeTruthy();
  await open(page, "agents");
  await expect(page.getByRole("heading", { name: "Who works on what" })).toBeVisible();
  await expect(page.getByText("There is no such place here")).toHaveCount(0);
  await open(page, "settings");
  await expect(page.getByRole("heading", { name: "Your own" })).toBeVisible();
  // There is no policy of the whole organization for them, and one of their team.
  await page.getByRole("link", { name: "Policy", exact: true }).click();
  await expect(page.getByText("Choose a team or repository above")).toBeVisible();
  await page.getByRole("button", { name: "Choose a place" }).click();
  await expect(page.getByRole("menuitem", { name: "Organization" })).toHaveCount(0);
  await page.getByRole("menuitem", { name: "Almanac" }).click();
  await expect(page.getByRole("heading", { name: "What is allowed at most" })).toBeVisible();
});

test.describe("on the first day", () => {
  test.use({ full: false });
  test("someone finds their own team, what is theirs, and how to begin, in the words they know", async ({ page, request }) => {
    const owner = Agent.owner(request);
    // Its name comes before that of the team they join, so it would be first in every list.
    await owner.use("access_create_team", { handle: "aardvark", name: "Aardvark" });
    await owner.use("access_create_team", { handle: "patisserie", name: "Patisserie" });
    const id = await joinAs(page, request, "Ottilie", "patisserie");
    const given = await owner.use("tickets_create", { team: "aardvark", title: "Count the ants" });
    await owner.use("tickets_update", { ticket: given.id, assignee: id });

    // From any page, with one key, in their own team.
    await open(page, "home");
    await expect(page.getByRole("heading", { name: "Inbox", level: 1 })).toBeVisible();
    await page.keyboard.press("c");
    const form = page.getByRole("dialog", { name: "New ticket" });
    await expect(form.getByLabel("Team")).toHaveValue("patisserie");
    await form.getByLabel("Title").fill("Bake for Saturday");
    await form.getByRole("button", { name: "Create ticket" }).click();
    await page.getByRole("status", { name: "Messages" }).getByRole("link", { name: "Open" }).click();
    await expect(page.getByRole("heading", { name: "Bake for Saturday", level: 1 })).toBeVisible();
    await expect(page.getByText("This came from outside")).toHaveCount(0);

    // What was given to them, from another team too.
    await open(page, "tickets");
    await expect(page.getByRole("button", { name: "Patisserie" })).toBeVisible();
    await page.getByRole("link", { name: "Yours", exact: true }).click();
    await expect(page.getByRole("link", { name: "Count the ants" })).toBeVisible();
    await expect(page.getByRole("link", { name: "Bake for Saturday" })).toHaveCount(0);

    // Nobody told them what things are called here.
    const box = page.getByRole("combobox", { name: "Find, do or ask" });
    for (const [words, offered] of [["write an issue", "New ticket"], ["my tickets", "Your tickets"], ["dark", "Appearance and language"], ["who can help me", "Help"], ["what do the agents do?", "Agents"], ["message ottilie", "New direct message"]] as const) {
      await open(page, "home");
      await expect(page.getByRole("heading", { name: "Inbox", level: 1 })).toBeVisible();
      await page.keyboard.press("Control+k");
      await box.fill(words);
      // Where a sentence is enough to begin, the same is offered a second time with these words in it.
      await expect(page.getByRole("option", { name: offered }).first()).toBeVisible();
    }
    // It is done on another page, and begins there by itself.
    await page.getByRole("option", { name: "New direct message" }).click();
    await expect(page.getByRole("dialog", { name: "New direct message" })).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(page.getByText("You are in no channel yet")).toBeVisible();
    // What only those who manage the organization can do is not offered.
    await open(page, "home");
    await expect(page.getByRole("heading", { name: "Inbox", level: 1 })).toBeVisible();
    await page.keyboard.press("Control+k");
    await box.fill("invite");
    await expect(page.getByRole("option", { name: "Members" }).first()).toBeVisible();
    await expect(page.getByRole("option", { name: "Invite someone" })).toHaveCount(0);
  });

  test("many pull requests that wait for the same say it once", async ({ page, request }) => {
    const owner = Agent.owner(request);
    const code = await Code.create(owner, "bakehouse", { "bread.txt": "flour, water, salt\n" });
    await asSam(request, "code_set_rule", { repo: code.id, rule: { pattern: "main", approvals: 1 }, reason: "Someone else tastes every loaf." });
    const loaves = ["rye", "oat", "corn", "spelt"];
    for (const loaf of loaves) {
      code.push(loaf, { [`${loaf}.txt`]: `${loaf}, water, salt\n` }, `Bake ${loaf} bread`);
      await owner.use("pulls_create", { unsure: {}, repo: code.id, branch: loaf, title: `Bake ${loaf} bread`, description: `${loaf}.` });
    }
    await signIn(page);
    await open(page, "pulls/open?repo=bakehouse");
    for (const loaf of loaves) await expect(page.getByRole("link", { name: `Bake ${loaf} bread` })).toBeVisible();
    await expect(page.getByText("Needs 1 more approval")).toHaveCount(1);
  });

  test("why a check failed is where the change waits, and the run leads back to the change", async ({ page, request }) => {
    const owner = Agent.owner(request);
    await owner.use("access_create_team", { name: "Cakes", handle: "cakes", visibility: "organization" });
    const weigh = `name = "Weigh"\non = [{ event = "pull.tried" }]\n[[steps]]\nid = "weigh"\nrun = "grep -q honey cake.txt || { echo the cake; echo has no honey; exit 1; }"\ncheck = "weigh"\n`;
    const code = await Code.create(owner, "cakes", { "cake.txt": "flour, honey\n", ".forge/workflows/weigh.toml": weigh });
    await asSam(request, "code_set_rule", { repo: code.id, rule: { pattern: "main", checks: ["weigh"] }, reason: "A cake without honey came back." });
    const machine = await Machine.attach(owner, code);
    code.push("plain", { "cake.txt": "flour\n" }, "Bake a plain cake");
    await signIn(page);
    await asSam(request, "pulls_create", { unsure: {}, repo: code.id, branch: "plain", title: "Bake a plain cake", description: "Honey is dear." });
    await machine.work();

    await open(page, "home");
    // Folded with whatever else holds up nobody, where other things are more urgent.
    const mine = page.getByRole("link", { name: "Bake a plain cake" }).first();
    const folded = page.getByRole("group").getByRole("heading", { name: "Yours, and holding nobody up" });
    await expect(mine.or(folded).first()).toBeVisible();
    if (!(await mine.isVisible())) await folded.click();
    await mine.click();
    await expect(page.getByRole("article").getByText("1 check did not pass: weigh.")).toBeVisible();
    await open(page, "pulls/open?repo=cakes");
    await page.getByRole("link", { name: "Bake a plain cake" }).click();
    const needed = page.locator("#needed");
    await expect(needed.getByText("has no honey")).toBeHidden();
    await needed.getByText("1 check did not pass: weigh.").click();
    await expect(needed.getByText("has no honey")).toBeVisible();
    await needed.getByRole("link", { name: "Open the run" }).click();
    await expect(page.getByRole("heading", { name: "Weigh", level: 1 })).toBeVisible();
    await expect(page.getByText("has no honey").first()).toBeVisible();
    await page.getByRole("main").getByRole("link", { name: "Bake a plain cake" }).first().click();
    await expect(page.getByRole("heading", { name: "Bake a plain cake", level: 1 })).toBeVisible();
  });

  test("a new agent says what it lacks before anyone can give it work", async ({ page, request }) => {
    const owner = Agent.owner(request);
    await owner.use("access_create_team", { name: "Glaze", handle: "glaze", visibility: "organization" });
    await signIn(page);
    await open(page, "agents/new");
    await page.getByLabel("Name", { exact: true }).fill("Glazier");
    await page.getByLabel("Instructions").fill("Glaze what is baked.");
    await page.getByRole("button", { name: "Create agent" }).click();
    await expect(page.getByRole("heading", { name: "Glazier", level: 1 })).toBeVisible();
    await expect(page.getByText("so nobody can give it work")).toBeVisible();
    await expect(page.getByRole("button", { name: "Assign a task" })).toHaveCount(0);
    await page.getByRole("link", { name: "Choose where it works" }).click();
    // The one part of the form that this is about is open, and no other.
    await expect(page.getByRole("group", { name: "Where" }).getByLabel("Access to Glaze")).toBeVisible();
    await expect(page.getByRole("group", { name: "Limits" })).toBeHidden();
  });
});
