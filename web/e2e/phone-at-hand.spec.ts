// Half an hour with one's agents, away from the desk, on a phone and with a finger (NAV-2, QUAL-7).
import { expect, test } from "./film";
import { Agent, open, signIn, toInbox } from "./product";

test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true, video: "off", full: false });

test("whoever leads agents answers, begins work, writes and stops one with a finger", async ({ page, request }) => {
  const sam = Agent.owner(request);
  await sam.use("access_create_team", { name: "Beehive", handle: "beehive" });
  await sam.use("access_create_team", { name: "Apiary shop", handle: "apiary-shop" });
  const me = (await sam.use("access_me", {})).id;
  const bees = [];
  for (const name of ["Drone", "Worker", "Forager"]) bees.push(await Agent.join(request, name, "beehive"));
  const [drone, worker, forager] = bees as [Agent, Agent, Agent];
  const ask = async (who: Agent, question: string) => {
    const { id } = await sam.use("tickets_create", { team: "beehive", title: `Work of ${question.slice(0, 20)}`, unrelated: true });
    const options = [{ label: "Yes", consequence: "It goes on today" }, { label: "No", consequence: "It rests" }];
    return who.use("decisions_ask", { conversation: `ticket:${id}`, question, about: [`ticket:${id}`], options, ask: [me] });
  };
  // Two ask the same, and one something else.
  await ask(drone, "May we open the hive in the rain before the honey is counted, although the bees do not like that?");
  await ask(worker, "May we open the hive in the rain before the honey is counted, although the bees do not like that?");
  await ask(forager, "Do we plant clover?");

  await signIn(page);
  await open(page, "home");
  // All of a long question can be read in the list.
  const row = page.locator(".home-row", { hasText: "May we open the hive" });
  const name = row.locator(".name");
  await expect(name).toBeVisible();
  expect(await name.evaluate((n) => n.scrollHeight <= n.clientHeight)).toBe(true);
  await row.getByRole("link").tap();
  const title = page.getByRole("heading", { level: 1 });
  await expect(title).toContainText("May we open the hive");
  // Nothing has to be scrolled to answer. Who asks is one step away.
  await expect(page.getByRole("button", { name: /^Answer/ })).toBeInViewport({ ratio: 1 });
  await expect(page.getByRole("checkbox", { name: /^Answer Drone/ })).toBeHidden();
  await page.getByText("Who asks this").tap();
  await expect(page.getByRole("checkbox", { name: /^Answer Drone/ })).toBeVisible();
  const count = page.getByRole("button", { name: "Next", exact: true });
  await expect(count).toBeVisible();
  await page.getByRole("button", { name: /^Answer/ }).tap();
  // It says that this was answered, and the next one is there from its top.
  await expect(page.getByText("Answered: Yes")).toBeVisible();
  await expect(title).toBeVisible();
  await expect(title).not.toContainText("May we open the hive");
  await expect(title).toBeInViewport();
  await toInbox(page);
  await expect(page.locator(".home-row", { hasText: "Do we plant clover?" })).toBeVisible();
  await expect(row).toHaveCount(0);

  // One sentence is new work, and it goes to an agent at once.
  const find = async (words: string) => {
    await page.getByRole("button", { name: /^Find/ }).filter({ visible: true }).tap();
    await page.getByRole("combobox", { name: "Find, do or ask" }).fill(words);
  };
  await find("Count the honey of the third hive");
  await page.getByRole("option", { name: "New ticket “Count the honey of the third hive”" }).tap();
  const form = page.getByRole("dialog", { name: "New ticket" });
  await expect(form.getByRole("textbox", { name: "Title" })).toHaveValue("Count the honey of the third hive");
  await form.getByRole("combobox", { name: "Team" }).selectOption({ label: "Beehive" });
  await expect(form.getByRole("textbox", { name: "Title" })).toHaveValue("Count the honey of the third hive");
  await form.getByRole("combobox", { name: "Assign to" }).fill("Forager");
  // The list waits for the keyboard of the phone, which a browser under test does not have. A tap before
  // that is tried again by scrolling the page behind, which nobody can do by hand, and the list goes with it.
  await expect(page.locator(".popover")).toHaveCSS("opacity", "1");
  await page.getByRole("option", { name: /^Forager/ }).tap();
  await form.getByRole("button", { name: "Create ticket" }).tap();
  await page.getByRole("status", { name: "Messages" }).getByRole("link", { name: "Open" }).tap();
  await expect(page.getByRole("heading", { name: "Count the honey of the third hive" })).toBeVisible();
  await expect(page.getByRole("paragraph").filter({ hasText: "works elsewhere and was told that it has this" })).toContainText("Forager");

  // One that goes wrong is found by its name, and told or stopped from its page.
  await find("Drone");
  await page.getByRole("option", { name: /^Drone/ }).first().tap();
  await expect(page.getByRole("button", { name: /^Message/ })).toBeVisible();
  await page.getByRole("button", { name: "Pause", exact: true }).tap();
  const why = page.getByRole("dialog", { name: "Pause" });
  await why.getByRole("textbox", { name: "Why" }).fill("It opens hives in the rain.");
  await why.getByRole("button", { name: "Pause", exact: true }).tap();
  await expect(page.getByRole("button", { name: "Let agent go on" })).toBeVisible();
  await page.getByRole("button", { name: /^Message/ }).tap();
  await expect(page.getByRole("textbox", { name: "Write to Drone" })).toBeVisible();
});
