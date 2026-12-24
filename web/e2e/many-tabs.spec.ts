// Someone who follows many agents has many tabs open. Over HTTP/1.1, as on one's own computer, a browser
// has six connections to a server for all of them.
import type { Page } from "@playwright/test";
import { expect, say, test } from "./film";
import { Agent, open, signIn } from "./product";

/** Browsers under test never hide a page, so this does it for them. */
const look = (page: Page, seen: boolean) =>
  page.evaluate((s) => {
    Object.defineProperty(document, "visibilityState", { value: s ? "visible" : "hidden", configurable: true });
    document.dispatchEvent(new Event("visibilitychange"));
  }, seen);

test("nine tabs all work, and the one that is looked at stays current", async ({ page, context, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { handle: "tabs", name: "Tabs", visibility: "organization" });
  await signIn(page);
  await say(page, "Sam keeps a tab for each thing to come back to.");
  await context.addInitScript(() => Object.defineProperty(document, "visibilityState", { value: "hidden", configurable: true }));
  const tabs: Page[] = [];
  for (let n = 1; n <= 8; n++) {
    const tab = await context.newPage();
    await open(tab, "tickets/tabs");
    await expect(tab.getByRole("heading", { level: 1 })).toBeVisible();
    tabs.push(tab);
  }
  const [first, last] = [tabs[0] as Page, tabs[7] as Page];
  await look(page, false);
  for (const [tab, title] of [[last, "Seen in the last tab"], [first, "Seen in the first tab"]] as const) {
    await look(tab, true);
    await expect(tab.getByText("No connection")).toHaveCount(0);
    await boss.use("tickets_create", { team: "tabs", title });
    await expect(tab.getByRole("link", { name: title })).toBeVisible();
    await look(tab, false);
  }
  // What happened while nobody looked is there on coming back.
  await boss.use("tickets_create", { team: "tabs", title: "Made while nobody looked" });
  await look(last, true);
  await expect(last.getByRole("link", { name: "Made while nobody looked" })).toBeVisible();
});
