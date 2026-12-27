import { expect, test } from "./film";
import { Agent, open, signIn } from "./product";

test("whoever plans answers what arrived, changes several and narrows a list without leaving the keyboard", async ({ page, request }) => {
  const sam = Agent.owner(request);
  await sam.use("access_create_team", { name: "Breakwater", handle: "breakwater", visibility: "organization" }).catch(() => undefined);
  await sam.use("access_create_team", { name: "Lighthouse", handle: "lighthouse" }).catch(() => undefined);
  const wren = await Agent.join(request, "Wren", "lighthouse");
  for (const [title, description] of [["Mend the pier", "Two planks are loose."], ["Paint the buoys", "They fade in the sun."], ["Sell the crane", "Nobody uses it."], ["Count the ropes", "Some are missing."]])
    await wren.use("tickets_create", { team: "breakwater", title, description, unrelated: true });
  const rook = await Agent.join(request, "Rook", "breakwater");
  const { id: held } = await sam.use("tickets_create", { team: "breakwater", title: "Dredge the channel", labels: ["water"], unrelated: true });
  await rook.use("tickets_claim", { ticket: held });

  await signIn(page);
  await open(page, "tickets/breakwater/triage");
  const here = page.getByRole("article");
  const rows = page.getByRole("list", { name: "Triage" }).locator(":scope > li");
  await expect(rows).toHaveCount(4);
  // What it says and who sent it are beside the list, without opening it.
  await expect(here).toContainText("Two planks are loose.");
  await expect(here).toContainText("Wren");
  // The first is open already, so one key goes to the second.
  await page.keyboard.press("j");
  await expect(here.getByRole("heading", { name: "Paint the buoys" })).toBeVisible();
  await page.keyboard.press("k");
  await expect(here.getByRole("heading", { name: "Mend the pier" })).toBeVisible();
  // One letter answers it, and the next one opens with the keyboard still in the list.
  await page.keyboard.press("a");
  await expect(here.getByRole("heading", { name: "Paint the buoys" })).toBeVisible();
  await expect(rows.first().getByRole("link")).toBeFocused();
  await page.keyboard.press("b");
  await expect(here.getByRole("heading", { name: "Sell the crane" })).toBeVisible();
  await page.keyboard.press("d");
  await page.getByRole("textbox", { name: "Why it will not be done" }).fill("It is rented out in May.");
  await page.getByRole("dialog").getByRole("button", { name: "Decline" }).click();
  await expect(here.getByRole("heading", { name: "Count the ropes" })).toBeVisible();
  await expect(rows).toHaveCount(1);

  // What nobody accepted yet is not among the open work.
  await open(page, "tickets/breakwater/open");
  await expect(page.getByRole("link", { name: "Mend the pier" })).toBeVisible();
  await expect(page.getByRole("link", { name: "Count the ropes" })).toHaveCount(0);

  // From the first to the last with Shift, and the choice stays from one change to the next.
  const bar = page.getByRole("region", { name: "Chosen tickets" });
  await page.keyboard.press("j");
  await page.keyboard.press("x");
  await page.keyboard.press("j");
  await page.keyboard.press("j");
  await page.keyboard.press("Shift+X");
  await expect(bar).toContainText("3 chosen");
  await page.keyboard.press("p");
  await page.getByRole("menuitem", { name: "High", exact: true }).click();
  await expect(page.getByText("3 tickets changed")).toBeVisible();
  await expect(bar).toContainText("3 chosen");
  // One of them is held, and the refusal says by whom.
  await page.keyboard.press("a");
  await expect(page.getByRole("menu", { name: "Change assignee" })).toBeVisible();
  // Few people are listed at once. Many are found by typing.
  const find = page.getByRole("searchbox", { name: "Type to find" });
  if (await find.isVisible()) await find.fill("nobody");
  await page.getByRole("menuitem", { name: "Nobody", exact: true }).click();
  await expect(page.getByText(new RegExp(`Change \\d, to ${held}: .* Nothing was changed`))).toBeVisible();
  await expect(bar).toContainText("3 chosen");
  // While the menu still closes, Escape is for the menu.
  await expect(page.getByRole("menu")).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(bar).toHaveCount(0);

  // The same list, narrowed. What is left can be changed there as well.
  await page.keyboard.press("f");
  await expect(page.getByRole("searchbox", { name: "Words" })).toBeFocused();
  await page.getByRole("combobox", { name: "Label" }).selectOption("water");
  await expect(page.getByRole("link", { name: "Mend the pier" })).toHaveCount(0);
  await page.getByRole("checkbox", { name: "Choose Dredge the channel" }).check();
  await expect(bar).toContainText("1 chosen");
});

test("a letter answers the one that the keys just came to, however fast they follow", async ({ page, request }) => {
  const sam = Agent.owner(request);
  await sam.use("access_create_team", { name: "Slipway", handle: "slipway", visibility: "organization" });
  await sam.use("access_create_team", { name: "Drydock", handle: "drydock" });
  const pim = await Agent.join(request, "Pim", "drydock");
  const names = ["Grease the rails", "Test the winch", "Order new chain", "Sweep the shed"];
  for (const title of names) await pim.use("tickets_create", { team: "slipway", title, description: "Before the spring.", unrelated: true });
  await signIn(page);
  await open(page, "tickets/slipway/triage");
  await expect(page.getByRole("article").getByRole("heading", { name: "Grease the rails" })).toBeVisible();
  // Three keys, one right after the other, without waiting for the page to follow.
  await page.evaluate(async () => {
    for (const key of ["j", "j", "a"]) {
      (document.activeElement ?? document.body).dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true }));
      await new Promise((go) => setTimeout(go));
    }
  });
  await expect(page.getByRole("list", { name: "Triage" }).locator(":scope > li")).toHaveCount(3);
  await expect(page.getByRole("article").getByRole("heading", { name: "Sweep the shed" })).toBeVisible();
  const left = await page.getByRole("list", { name: "Triage" }).getByRole("link").allTextContents();
  expect(left).toEqual(["Grease the rails", "Test the winch", "Sweep the shed"]);
  await expect(page).toHaveURL(/ticket=/);
});

test("a menu with many choices is searched by typing", async ({ page, request }) => {
  const sam = Agent.owner(request);
  await sam.use("access_create_team", { name: "Quay", handle: "quay" }).catch(() => undefined);
  for (let n = 1; n <= 13; n++) await Agent.join(request, `Gull ${n}`, "quay");
  await sam.use("tickets_create", { team: "quay", title: "Sweep the quay", unrelated: true });
  await signIn(page);
  await open(page, "tickets/quay/open");
  await page.getByRole("checkbox", { name: "Choose Sweep the quay" }).check();
  await page.keyboard.press("a");
  await page.keyboard.type("gull 12");
  await expect(page.getByRole("menuitem")).toHaveCount(1);
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(page.getByText("1 ticket changed")).toBeVisible();
  await expect(page.locator(".ticket-who", { hasText: "Gull 12" })).toBeVisible();
});
