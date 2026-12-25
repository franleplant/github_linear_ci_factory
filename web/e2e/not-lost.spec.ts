// What someone typed is still there after whatever went wrong.
import { expect, test } from "./film";
import { Agent, open, signIn } from "./product";

test.use({ full: false });

test("a ticket that was being written outlasts closing it, loading the page, another team and the end of the session", async ({ page, request }) => {
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { name: "Lanterns", handle: "lanterns", visibility: "organization" });
  await owner.use("access_create_team", { name: "Wicks", handle: "wicks", visibility: "organization" });
  await signIn(page);
  await open(page, "tickets");
  const form = page.getByRole("dialog", { name: "New ticket" });
  const title = form.getByLabel("Title");
  const about = form.getByLabel("Description");
  const start = async () => {
    await expect(page.getByRole("heading", { name: "Tickets", level: 1 })).toBeVisible();
    await page.keyboard.press("c");
    await expect(form).toBeVisible();
  };
  const close = async () => {
    await page.keyboard.press("Escape");
    await expect(form).toHaveCount(0);
  };
  const isThere = async () => {
    await expect(title).toHaveValue("The lantern smokes");
    await expect(about).toHaveValue("Only when the wick is long.");
  };
  await start();
  await expect(form.getByText("What you typed before")).toHaveCount(0);
  await title.fill("The lantern smokes");
  await about.fill("Only when the wick is long.");
  await form.getByLabel("Team").selectOption("wicks");
  await isThere();
  await close();
  await start();
  await expect(form.getByText("What you typed before is here again.")).toBeVisible();
  await isThere();
  await expect(form.getByLabel("Team")).toHaveValue("wicks");
  await page.reload();
  await start();
  await isThere();

  // The session ends while it is open.
  await page.context().clearCookies();
  await form.getByRole("button", { name: "Create ticket" }).click();
  await expect(page.getByRole("heading", { name: "Sign in to Plumbline" })).toBeVisible();
  await expect(page.getByText("What you were writing is kept")).toBeVisible();
  await page.getByRole("button", { name: "Sign in with a passkey" }).click();
  await start();
  await isThere();
  await form.getByRole("button", { name: "Create ticket" }).click();
  await expect(page.getByRole("heading", { name: "The lantern smokes", level: 1 })).toBeVisible();

  // Once it is sent, nothing of it is left, and what is not wanted can be thrown away.
  await open(page, "tickets");
  await start();
  await expect(title).toHaveValue("");
  await title.fill("Something else");
  await close();
  await start();
  await form.getByRole("button", { name: "Start over" }).click();
  await expect(title).toHaveValue("");
  await expect(title).toBeFocused();
  await close();
  await start();
  await expect(form.getByText("What you typed before")).toHaveCount(0);
});

test("what is sent while the connection is lost says so, and sending it again makes one", async ({ page, request }) => {
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { name: "Beacons", handle: "beacons", visibility: "organization" });
  await signIn(page);
  await open(page, "tickets?team=beacons");
  await expect(page.getByRole("heading", { name: "Tickets", level: 1 })).toBeVisible();
  await page.keyboard.press("c");
  const form = page.getByRole("dialog", { name: "New ticket" });
  await form.getByLabel("Team").selectOption("beacons");
  await form.getByLabel("Title").fill("Light the beacon");
  // It arrives and is done, and only the answer never comes back.
  await page.route("**/tickets.create", async (route) => {
    await route.fetch();
    await route.abort();
  });
  await form.getByRole("button", { name: "Create ticket" }).click();
  await expect(form.getByText("this may not be done yet")).toBeVisible({ timeout: 15_000 });
  await expect(form.getByLabel("Title")).toHaveValue("Light the beacon");
  await page.unroute("**/tickets.create");
  await form.getByRole("button", { name: "Create ticket" }).click();
  await expect(page.getByRole("heading", { name: "Light the beacon", level: 1 })).toBeVisible();
  const { items } = await owner.use("tickets_list", { team: "beacons" });
  expect(items).toHaveLength(1);
});

test("an agent and a workflow that were not saved are there again", async ({ page }) => {
  await signIn(page);
  await open(page, "agents/new");
  await page.getByLabel("Name", { exact: true }).fill("Lamplighter");
  await page.getByLabel("Instructions").fill("Light every lamp at dusk.");
  await open(page, "home");
  await open(page, "agents/new");
  await expect(page.getByText("What you typed before is here again.")).toBeVisible();
  await expect(page.getByLabel("Instructions")).toHaveValue("Light every lamp at dusk.");
  await page.getByRole("button", { name: "Start over" }).click();
  await expect(page.getByLabel("Instructions")).toHaveValue("");

  await open(page, "workflows/new");
  await page.locator(".starter").nth(1).click();
  await open(page, "home");
  await open(page, "workflows/new");
  await expect(page.getByText("What you typed before is here again.")).toBeVisible();
  await expect(page.locator(".starter").nth(1)).toHaveAttribute("aria-pressed", "true");
});
