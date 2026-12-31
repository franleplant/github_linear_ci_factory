import { expect, look, say, test } from "./film";
import { member } from "./person";
import { Agent, open, org } from "./product";

test.use({ full: false });

test("whoever leads a goal that shows only later says when to look again, and is not asked until then", async ({ page, request, browser }) => {
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { handle: "nougat-yard", name: "Nougat yard" });
  const rita = await member(browser, "Rita Nougat");
  await owner.use("access_give", { place: "team:nougat-yard", to: { member: rita.id }, level: "manage" });
  const nico = await Agent.join(request, "Nougat helper", "nougat-yard", "Works in a program of its own");
  await owner.use("access_set_sponsor", { agent: nico.id, sponsor: { member: rita.id } });
  await page.context().addCookies(rita.cookies);
  const as = async (op: string, data: object) => {
    const r = await page.request.post(`/api/v1/${org}/${op}`, { data });
    expect(r.ok(), await r.text()).toBe(true);
    return (await r.json()).output;
  };
  const goal = (await as("projects.create", { name: "Order nougat online", goal: "In a month, twenty orders of nougat come by the website.", teams: ["nougat-yard"], lead: rita.id, state: "active" })).id as string;
  const ticket = (await as("tickets.create", { team: "nougat-yard", title: "Build the nougat form", project: goal, unrelated: true })).id as string;
  const { epoch } = (await nico.use("tickets_claim", { ticket })).hold;
  await nico.use("tickets_note", { ticket, epoch, progress: "The form is there." });
  await nico.use("tickets_finish", { ticket, epoch });

  await open(page, "home");
  await page.getByRole("link", { name: "Is it reached? Order nougat online" }).first().click();
  await open(page, `plans/p/${goal}`);
  await say(page, "Every ticket is closed, but whether twenty orders come shows only in a month.");
  await page.getByRole("button", { name: "Look again later" }).click();
  const day = new Date(Date.now() + 31 * 86_400_000).toISOString().slice(0, 10);
  const form = page.getByRole("dialog", { name: "Look again later" });
  await form.getByLabel("On which day").fill(day);
  await form.getByLabel("What should be true then").fill("Twenty orders came by the website.");
  await look(page);
  await form.getByRole("button", { name: "Look again then" }).click();
  await expect(page.getByText("looks at it again on")).toBeVisible();
  await expect(page.getByText("Twenty orders came by the website.")).toBeVisible();
  await say(page, "The page says when she looks again, and what should be true then.");
  await look(page);
  await open(page, "home");
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  await expect(page.getByRole("link", { name: "Is it reached? Order nougat online" })).toHaveCount(0);

  // She can still say it before that day, and then nobody looks again.
  await open(page, `plans/p/${goal}`);
  await page.getByRole("button", { name: "It is reached" }).click();
  await expect(page.getByRole("heading", { name: "What came of it" })).toBeVisible();
  await expect(page.getByText("looks at it again on")).toHaveCount(0);
});
