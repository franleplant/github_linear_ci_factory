import { expect, say, test } from "./film";
import { member } from "./person";
import { Agent, asSam, open } from "./product";
import { Code } from "./machine";

test.use({ video: "off", full: false });

test("a reviewer who asks several agents for the same says it once for all of them, and sees whether it helps", async ({ browser, request }) => {
  test.setTimeout(45_000);
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { handle: "clockwork", name: "Clockwork" });
  const code = await Code.create(boss, "clock-tower", { "hands.md": "Begun\n" });
  const place = `repo:${code.id}`;
  const vera = await member(browser, "Vera Pendulum");
  for (const to of [place, "team:clockwork"]) await asSam(request, "access_give", { place: to, to: { member: vera.id }, level: "manage" });
  const agents: Agent[] = [];
  for (const name of ["Cog maker", "Spring winder", "Dial painter", "Chime tuner"]) {
    const a = await Agent.at(request, name, place);
    await asSam(request, "access_add_to_team", { team: "clockwork", member: a.id });
    agents.push(a);
  }
  const [cog, spring, dial, chime] = agents as [Agent, Agent, Agent, Agent];
  let n = 0;
  const proposes = async (by: Agent, title: string): Promise<number> => {
    const branch = `part-${++n}`;
    code.push(branch, { [`${branch}.md`]: `${title}\n` }, title);
    const { pull } = await by.use("pulls_create", { repo: code.id, branch, title, description: `${title}.`, unsure: {} });
    await by.use("pulls_ask_review", { pull: pull.id, who: [{ member: vera.id }] });
    return pull.id;
  };
  const context = await browser.newContext();
  await context.addCookies(vera.cookies);
  const page = await context.newPage();
  const asks = async (pull: number, words: string) => {
    await open(page, `pulls/${pull}`);
    await page.getByRole("button", { name: /^Request changes/ }).click();
    await page.getByRole("dialog").getByLabel("What has to change").fill(words);
    await page.getByRole("dialog").getByRole("button", { name: "Request changes" }).click();
    await expect(page.getByText("You asked for changes").first()).toBeVisible();
  };

  // The first time it is a review like any other.
  await asks(await proposes(cog, "Cut the small cog"), "Thanks. Add the unit to every measure in the guide.");
  await expect(page.locator(".agent-asked")).toHaveCount(0);

  // The second time the page notices, with the sentence that is the same and nothing else.
  await asks(await proposes(spring, "Wind the main spring"), "Good name, and it winds the right way round. Please add the unit to each measure in the guide. Then it can go in with the others.");
  const before = page.locator(".agent-asked");
  await expect(before).toContainText("You asked 1 agent for much the same before");
  await expect(before.locator("q")).toHaveText("Please add the unit to each measure in the guide.");
  await expect(before.getByRole("link", { name: /Cut the small cog/ })).toBeVisible();
  await asks(await proposes(dial, "Paint the dial"), "The unit is missing. Add the unit to every measure in the guide.");
  await expect(before).toContainText("You asked 2 agents for much the same before");
  await say(page, "Vera asked a third agent for the same. The page says so.");

  await before.getByRole("button", { name: "Say it once for all of them" }).click();
  const form = page.getByRole("dialog");
  await expect(form.getByLabel("What should the agent do from now on?")).toHaveValue("Add the unit to every measure in the guide.");
  await form.getByRole("button", { name: "Choose where to keep it" }).click();
  await expect(page.getByRole("radio", { name: /All agents of .*Clockwork.*reaches 4 agents/ })).toBeChecked();
  await expect(page.getByText("It reaches all 3 agents that you asked.")).toBeVisible();
  await page.getByRole("button", { name: "Keep exactly this" }).click();
  await expect(page.getByText("People asked for it in 3 reviews in the week before.")).toBeVisible();
  const correction = page.url();

  // One was told and does it all the same. Whoever asks again learns that, and the count goes on.
  expect((await chime.use("home_show", {}))._from_a_person.from_now_on).toEqual(["Add the unit to every measure in the guide."]);
  await asks(await proposes(chime, "Tune the chime"), "Add the unit to every measure in the guide.");
  await expect(before).toContainText("The agent was told this");
  await before.getByRole("link", { name: "See whether it helps" }).click();
  await expect(page).toHaveURL(correction);
  await expect(page.getByText("People asked for it in 3 reviews in the week before. 1 time since they were told.")).toBeVisible();
  await expect(page.getByText("Something that is checked holds better than something that is read.")).toBeVisible();

  // Taken back, it says nothing any more, and those who heard it are told.
  await page.getByRole("button", { name: "Retire" }).click();
  await page.getByRole("dialog").getByLabel("Why").fill("The guide has a table of units now.");
  await page.getByRole("dialog").getByRole("button", { name: "Retire" }).click();
  await expect(page.getByText("Retired", { exact: true }).first()).toBeVisible();
  await context.close();
});
