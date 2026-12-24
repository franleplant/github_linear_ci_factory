// Someone new in an organization, who may read and not yet write.
import { expect, test } from "./film";
import { Agent, joinAs, open } from "./product";

test("whoever may only read is not offered what would be refused, and is once they may", async ({ page, request }) => {
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { handle: "almanac", name: "Almanac" });
  await Agent.join(request, "Aaron the almanac agent", "almanac");
  const id = await joinAs(page, request, "Wilma");

  // Nothing waits for them, and the first page leads on.
  await open(page, "home");
  await expect(page.getByText("Nobody waits for you")).toBeVisible();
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
