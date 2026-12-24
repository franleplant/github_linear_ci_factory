import { expect, look, say, test } from "./film";
import { Agent, open, signIn } from "./product";

test("all agent work for a goal is paused in one action, and goes on in another", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Piers", handle: "piers", visibility: "organization" });
  const crane = await Agent.join(request, "Crane", "piers");
  const tug = await Agent.join(request, "Tug", "piers");
  const goal = (await boss.use("initiatives_create", { name: "Open the new pier", teams: ["piers"], goal: "Ships can moor there in spring." })).id as string;
  const project = (await boss.use("projects_create", { name: "Pier lights", teams: ["piers"], initiative: goal })).id as string;
  const add = async (title: string) => (await boss.use("tickets_create", { team: "piers", title, project })).id as string;
  const lamps = await add("Mount the pier lamps");
  const cable = await add("Lay the pier cable");
  await add("Paint the bollards");
  const held = (await crane.use("tickets_claim", { ticket: lamps })).hold.epoch as number;
  await tug.use("tickets_claim", { ticket: cable });

  await signIn(page);
  await open(page, `plans/i/${goal}`);
  await say(page, "Two agents work for this goal. Now the goal is about to change.");
  await page.getByRole("button", { name: "Steer agent work" }).click();
  const dialog = page.getByRole("dialog", { name: "Steer agent work" });
  await expect(dialog.getByRole("list", { name: "What goes on now" }).getByRole("listitem")).toHaveCount(2);
  await expect(dialog).toContainText("1 open ticket that no agent has yet");
  await say(page, "Before anything happens, Sam sees what a pause would cover.");
  await dialog.getByLabel("Why").fill("The pier moves to the north side");
  await look(page);
  await page.screenshot({ path: "../evidence-out/steer-dialog.png" });
  await dialog.getByRole("button", { name: "Pause agent work" }).click();

  const card = page.locator(".steering");
  await expect(card).toContainText("Agent work is paused");
  await expect(card).toContainText("2 agents have not said where they stand since");
  await say(page, "Both keep their tickets, and are told. Nobody can take the third one.");
  await expect(crane.use("tickets_claim_next", { team: "piers" })).resolves.toEqual({ ticket: null });
  await crane.use("tickets_note", { ticket: lamps, epoch: held, progress: "Four of nine lamps hang. The rest are in the shed." });
  await expect(card).toContainText("1 agent has not said where it stands since");
  await expect(card).not.toContainText("Mount the pier lamps");
  await look(page);
  await say(page, "Crane wrote where it stands. Tug has not yet, and that is easy to see.");
  await page.screenshot({ path: "../evidence-out/steered.png" });

  await card.getByRole("button", { name: "Resume agent work" }).click();
  await expect(page.locator(".steering")).toHaveCount(0);
  await say(page, "With one click, all of it goes on from where it was.");
  await crane.use("tickets_release", { ticket: lamps, epoch: held });
});
