// Someone who never saw a workflow makes one (WF-2, WF-4, WF-9, WF-15): the idea typed into the search box,
// drawn without code, tried on a ticket, turned on, seen failing on Now, repaired, and run again.
import { expect, test } from "./film";
import { Mind } from "./mind";
import { Agent, backTo, open, signIn } from "./product";

test.use({ video: "off", full: false });

test("someone automates work without a manual, and repairs it when it fails", async ({ page, request }) => {
  test.setTimeout(150_000);
  page.setDefaultTimeout(20_000);
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Kite makers", handle: "kite-makers", visibility: "organization" });
  const mind = new Mind(() => ({ uses: [["finish", { outcome: "done", summary: "The tail is too short for strong wind." }]] }), 100);
  const address = await mind.start();
  try {
    await boss.use("providers_connect", { kind: "compatible", name: "Kite models", address, uses: ["agents"], models: [{ name: "kite-large", context: 100000, output: 4000, costs: { input: 3, output: 15 } }] });
    await boss.use("agents_save", { text: 'name = "Kite looker"\nabout = "Looks into what goes wrong with kites"\nmodel = "kite-large"\ninstructions = "Say what causes it."\nlimits = { dollars = 1 }\n' });
    const channel = (await boss.use("chat_create_channel", { name: "kite-talk", teams: ["kite-makers"] })).id as string;
    const ticket = async (title: string) => (await boss.use("tickets_create", { team: "kite-makers", title })).id as string;
    const [falls, spins] = [await ticket("The red kite falls at noon"), await ticket("The blue kite spins and spins")];
    await signIn(page);

    // The idea, in the words it was had in.
    await open(page, "home");
    const idea = "When a ticket gets the label windy, let an agent look and tell kite-talk";
    await expect(page.getByRole("heading", { name: "Inbox", level: 1 })).toBeVisible();
    await page.keyboard.press("Control+k");
    await page.getByRole("combobox", { name: "Find, do or ask" }).fill(idea);
    await page.getByRole("option", { name: `New workflow “${idea}”` }).click();
    await expect(page.getByRole("heading", { name: "New workflow" })).toBeVisible();

    // What starts it is the first question, and nothing is called a mistake before anyone came to it.
    const panel = page.getByRole("complementary", { name: "Details" });
    await panel.getByLabel("When", { exact: true }).selectOption({ label: "A ticket gets a label" });
    await panel.getByLabel("Which label").fill("windy");
    await expect(page.getByRole("button", { name: /^Starts with/ })).toContainText("A ticket gets the label windy");
    await expect(page.locator(".write-bar")).toContainText("Not finished");
    await expect(page.getByText(/mistake/)).toHaveCount(0);
    await page.getByRole("button", { name: "Add a step at the start" }).click();
    await page.getByRole("menuitem", { name: /^Agent/ }).click();
    await panel.getByRole("combobox", { name: "Agent" }).selectOption({ label: "Kite looker: Looks into what goes wrong with kites" });
    await expect(panel.getByLabel("Task")).toHaveValue("Look at {{ event.subject }}. ");
    await page.getByRole("button", { name: "Add a step after Kite looker" }).click();
    await page.getByRole("menuitem", { name: /^Message/ }).click();
    await expect(page.locator(".write-bar")).toContainText("Not finished");
    await panel.getByRole("combobox", { name: "To", exact: true }).selectOption({ label: "#kite-talk" });
    await panel.getByRole("button", { name: "What Kite looker reported" }).click();
    await expect(page.getByRole("button", { name: /^Tell #kite-talk/ })).toContainText("What Kite looker reported");
    await expect(page.locator(".write-bar")).toContainText("No mistakes found");
    // Choosing the channel lets the workflow write there.
    await page.getByRole("button", { name: "Save workflow" }).click();
    await expect(page.getByRole("heading", { name: "A ticket gets the label windy", level: 1 })).toBeVisible();
    await expect(panel.getByText("Change things in kite-talk")).toBeVisible();

    // Nothing happened yet that it listens for, so it is tried on a ticket.
    await page.getByRole("link", { name: "Test this" }).click();
    await page.getByLabel("Which ticket").fill("red kite");
    await page.getByRole("option", { name: "The red kite falls at noon" }).click();
    await page.getByRole("button", { name: "Test workflow" }).click();
    await expect(page.getByText("This was a test. Nothing outside of it changed.")).toBeVisible();
    await expect(page.getByText("This ticket does not have that label")).toBeVisible();
    await backTo(page, "A ticket gets the label windy");
    // It is there as it was left, which was at its test.
    await page.getByRole("navigation", { name: "About this workflow" }).getByRole("link", { name: "Runs" }).click();

    await expect(page.getByText("Turn it on, and it starts with: A ticket gets the label windy")).toBeVisible();
    await page.getByRole("button", { name: "Turn on" }).click();
    await page.getByRole("dialog").getByRole("button", { name: "Turn on" }).click();
    await expect(page.getByText("It starts with: A ticket gets the label windy", { exact: true })).toBeVisible();
    await boss.use("tickets_update", { ticket: falls, labels: ["windy"] });
    const runs = page.locator("#main").getByRole("listitem");
    await expect(runs.filter({ hasText: "The red kite falls at noon" })).toContainText("Succeeded", { timeout: 30_000 });
    // A later edit of the same ticket is no new label.
    await boss.use("tickets_update", { ticket: falls, title: "The red kite falls at one" });

    // Someone changes it as text and forgets what it may do.
    const id = page.url().split("/w/")[1]?.split(/[/?]/)[0] ?? "";
    const { version } = await boss.use("workflows_get", { workflow: id });
    await boss.use("workflows_save", { workflow: id, text: (version.text as string).replace(`write = ["channel:${channel}"]\n`, "") });
    await boss.use("tickets_update", { ticket: spins, labels: ["windy"] });
    await expect(runs.filter({ hasText: "The blue kite spins and spins" })).toContainText("Failed", { timeout: 30_000 });
    await expect(runs.filter({ hasText: "The red kite" })).toHaveCount(1);

    // Now says it with the reason, and each step from there is the next thing to do.
    await page.getByRole("navigation", { name: "Main screens" }).getByRole("link", { name: "Inbox" }).click();
    const fails = "The workflow “A ticket gets the label windy” fails";
    await page.getByRole("button", { name: fails }).or(page.getByRole("link", { name: fails })).first().click();
    await expect(page.getByText(/This workflow may not change things in/)).toContainText("kite-talk");
    await page.getByRole("link", { name: "Open", exact: true }).click();
    await page.getByRole("link", { name: "Change the workflow" }).click();
    const lacks = page.getByRole("status", { name: "What it may not do yet" });
    await expect(lacks).toContainText("Tell #kite-talk will be refused");
    // It is read whole on the narrowest screen too.
    const size = page.viewportSize();
    await page.setViewportSize({ width: 320, height: 700 });
    await expect.poll(() => page.evaluate(() => document.documentElement.scrollWidth)).toBe(320);
    if (size) await page.setViewportSize(size);
    await lacks.getByRole("button", { name: "Let it" }).click();
    await expect(lacks).toHaveCount(0);
    await page.getByRole("button", { name: "Save workflow" }).click();
    await page.getByRole("button", { name: "Run again with the change" }).getByText("Run again with the change").click();
    await expect(page.locator(".object header").first()).toContainText("Succeeded", { timeout: 30_000 });
    await expect(page.getByRole("listitem").filter({ hasText: "Kite looker" }).first()).toContainText("Reused");
    const said = (await boss.use("chat_read", { conversation: `channel:${channel}` })).messages as { text?: string }[];
    expect(said.filter((m) => JSON.stringify(m).includes("The tail is too short")).length).toBe(2);
    await open(page, "home");
    await expect(page.getByRole("heading", { name: "Inbox", level: 1 })).toBeVisible();
    await expect(page.getByText(fails)).toHaveCount(0);

    // What runs at certain times is said by the day and the hour.
    await open(page, "workflows/new");
    await panel.getByLabel("When", { exact: true }).selectOption({ label: "At certain times" });
    await panel.getByLabel("How often").selectOption({ label: "Every week" });
    await panel.getByLabel("On", { exact: true }).selectOption({ label: "Friday" });
    await panel.getByLabel("At", { exact: true }).fill("16:30");
    await expect(page.getByRole("button", { name: /^Starts with/ })).toContainText("Friday at 4:30");
  } finally {
    // Nothing of other scripts may be given a model that is gone.
    for (const w of (await boss.use("workflows_list", { place: "org" })).items.filter((x: { name: string }) => x.name === "A ticket gets the label windy")) await boss.use("workflows_pause", { workflow: w.id });
    for (const x of (await boss.use("providers_list", {})).items.filter((x: { name: string }) => x.name === "Kite models")) await boss.use("providers_disconnect", { provider: x.id });
    mind.stop();
  }
});
