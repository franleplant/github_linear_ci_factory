import { expect, look, say, test } from "../film";
import { Code } from "../machine";
import { Agent, signIn } from "../product";
import { Reader } from "./ears";

test("someone who cannot see the screen works by ear, with the keyboard alone", { tag: "@film" }, async ({ page, request }) => {
  const sam = Agent.owner(request);
  await sam.use("access_create_team", { name: "Lantern", handle: "lantern", visibility: "organization" });
  const me = (await sam.use("access_me", {})).id as string;
  const wick = await Agent.join(request, "Wick", "lantern");
  const { id: channel } = await sam.use("chat_create_channel", { name: "lamps", purpose: "Every lamp on the coast" });
  await sam.use("chat_post", { conversation: `channel:${channel}`, text: "The first lamp is lit." });
  await wick.use("chat_join_channel", { channel });
  const ticket = await wick.use("tickets_create", { team: "lantern", title: "Buy oil for the winter" });
  const options = [
    { label: "Whale oil", consequence: "Burns bright" },
    { label: "Rape oil", consequence: "Costs half" },
  ];
  await wick.use("decisions_ask", { conversation: `ticket:${ticket.id}`, question: "Which oil should I buy?", options, recommended: 1, ask: [me], about: [`ticket:${ticket.id}`] });
  const code = await Code.create(sam, "lantern-code", { "lamp.sh": "echo dark\n" });
  code.push("bright", { "lamp.sh": "echo bright\n" }, "Light it");
  await sam.use("pulls_create", { unsure: {}, repo: code.id, branch: "bright", title: "Let the lamp be bright", description: "Ships want to see it." });

  await signIn(page);
  const ear = new Reader(page);
  await ear.start();
  await say(page, "Sam cannot see this screen. A screen reader, Orca, says what is on it, and Sam uses only the keyboard. What Orca says is written here.");

  await say(page, "H goes from heading to heading.");
  await ear.press("ctrl+Home");
  await ear.until("h", /Which oil should I buy\?/);
  await say(page, "An agent, Wick, waits for an answer. B goes from button to button.");
  await ear.until("b", /Rape oil/);
  await ear.press("Return");
  await expect.poll(async () => (await sam.use("decisions_list", { mine: true })).items.length).toBe(0);

  await say(page, "Next, a new ticket.");
  await ear.follow(/^Work, link/);
  await ear.follow(/^Tickets, link/);
  await ear.press("ctrl+Home");
  expect(await ear.until("b", /New ticket/)).toMatch(/opens dialog/);
  expect(await ear.press("Return")).toMatch(/Title, entry required/);
  // Too early on purpose: whoever cannot see the red text has to hear what is missing.
  expect(await ear.press("ctrl+Return")).toMatch(/Fill in “Title” first/);
  await ear.type("Trim the wick");
  expect(await ear.press("ctrl+Return")).toMatch(/Trim the wick, heading 1/);

  await say(page, "Someone writes while Sam is in a channel.");
  await ear.follow(/^Talk, link/);
  const opened = await ear.follow(/^lamps, link|, lamps, link/);
  // Opening one does not read all there is in it.
  expect(opened).not.toContain("The first lamp is lit.");
  await page.waitForTimeout(1500);
  await wick.use("chat_post", { conversation: `channel:${channel}`, text: "A third lamp needs oil." });
  await expect.poll(() => ear.heard()).toContain("A third lamp needs oil.");
  await say(page, `“${await ear.heard()}”`);

  await say(page, "And a change to the code. What speaks for it is said before the code itself.");
  await ear.follow(/^Work, link/);
  await ear.follow(/^Pull requests, link/);
  expect(await ear.follow(/Let the lamp be bright, link/)).toMatch(/Let the lamp be bright, heading 1/);
  await ear.until("Down", /makes no claims/);
  await look(page);
});
