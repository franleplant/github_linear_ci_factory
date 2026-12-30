import { expect, look, say, test } from "./film";
import { member } from "./person";
import { Agent, asSam, open } from "./product";

test.use({ full: false });

test("a person stops an agent from outside that keeps trying, and says what is missing in a ticket that several left", { tag: "@film" }, async ({ page, request, browser }) => {
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { handle: "ferry-desk", name: "Ferry desk" });
  const runa = await member(browser, "Runa Holm");
  await owner.use("access_give", { place: "team:ferry-desk", to: { member: runa.id }, level: "write" });
  const crew: Agent[] = [];
  for (const name of ["Ferry caller", "Ferry clerk", "Ferry scout"]) {
    const a = await Agent.join(request, name, "ferry-desk", "Helps at the ferry desk");
    await asSam(request, "access_set_sponsor", { agent: a.id, sponsor: { member: runa.id } });
    crew.push(a);
  }
  await page.context().addCookies(runa.cookies);
  const [caller] = crew as [Agent, Agent, Agent];
  for (let n = 0; n < 6; n++) await caller.use("access_create_team", { handle: "ferry-robots", name: "Ferry robots" }).then(() => expect(n, "it was allowed").toBe(-1), () => {});

  await open(page, "home");
  const line = page.getByRole("link", { name: "Ferry caller kept trying what it was refused" }).first();
  await expect(line).toBeVisible();
  await say(page, "Ferry caller runs in a program of its own. It was refused the same thing six times, and that is one line for Runa, who answers for it.");
  await look(page);
  await line.click();
  await expect(page.getByText("6 times").first()).toBeVisible();
  await page.getByRole("button", { name: "Pause", exact: true }).first().click();
  await say(page, "Runa pauses it from here. Whoever wonders why it does nothing reads the reason.");
  await look(page);
  await page.getByRole("dialog").getByRole("button", { name: "Pause" }).click();
  await expect.poll(async () => String(await caller.use("tickets_list", { place: "team:ferry-desk" }).catch((e: Error) => e))).toContain("is paused");
  await expect(page.getByText("Paused", { exact: true }).first()).toBeVisible();
  await page.getByRole("button", { name: "Decide", exact: true }).first().click();
  const decide = page.getByRole("dialog");
  await decide.getByLabel("What was it?").selectOption("problem");
  await decide.getByRole("textbox").first().fill("Nobody needs a team of robots. Its own program has to stop asking.");
  await decide.getByRole("button", { name: "Decide" }).click();
  await expect(decide).toBeHidden();

  const ticket = (await owner.use("tickets_create", { team: "ferry-desk", title: "Print the winter timetable", unrelated: true })).id as string;
  for (const [i, findings] of [[1, "There is no winter timetable to print."], [2, "I found only the summer times."], [1, "Still nothing to print."]] as const) {
    const a = crew[i] as Agent;
    const epoch = (await a.use("tickets_claim", { ticket })).hold.epoch as number;
    await a.use("tickets_note", { ticket, epoch, progress: "", findings, next: "" });
    await a.use("tickets_release", { ticket, epoch });
  }
  const passed = page.getByRole("link", { name: /2 agents took “Print the winter timetable” and left it/ }).first();
  await expect(async () => {
    await open(page, "home");
    await expect(passed).toBeVisible({ timeout: 3000 });
  }).toPass({ timeout: 30_000 });
  await passed.click();
  await page.getByText("What happened").first().click();
  await expect(page.getByText("There is no winter timetable to print.").first()).toBeVisible();
  await say(page, "Two agents took the same ticket and left it, one after the other. Each says why.");
  await look(page);
  await page.getByRole("button", { name: "Tell them what to do" }).first().click();
  await page.getByRole("dialog").getByRole("textbox").first().fill("The winter times are in the blue folder at the desk. Ask Runa for a scan.");
  await look(page);
  await page.getByRole("dialog").getByRole("button", { name: "Send" }).click();
  await expect(page.getByRole("dialog")).toBeHidden();

  await open(page, `tickets/t/${ticket}`);
  await expect(page.getByText("The winter times are in the blue folder at the desk.").first()).toBeVisible();
  await say(page, "What Runa says stands on the ticket, for whoever takes it next.");
  await look(page);
});
