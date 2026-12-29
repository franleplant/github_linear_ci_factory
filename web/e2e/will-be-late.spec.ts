import { expect, test } from "./film";
import { Agent, asSam, open, signIn } from "./product";

test.use({ video: "off", full: false });

test("a late goal waits for you, keeps its target, and then gets another", async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Atlas room", handle: "atlas-room", visibility: "organization" });
  const sewer = await Agent.join(request, "Page sewer", "atlas-room");
  const sam = (await asSam(request, "access.me", {})).output.id as string;
  const atlas = (await boss.use("projects_create", { name: "Atlas in two volumes", teams: ["atlas-room"], state: "active", target: "2026-01-15", lead: sam })).id as string;
  const sew = (await boss.use("tickets_create", { team: "atlas-room", title: "Sew the maps in", project: atlas, unrelated: true })).id as string;
  await sewer.use("decisions_ask", { conversation: `ticket:${sew}`, question: "Which thread for the atlas?", options: [{ label: "Linen" }, { label: "Silk" }], ask: [sam], about: [`ticket:${sew}`] });

  await signIn(page);
  await open(page, "plans");
  const row = page.locator(".project-rows > li").filter({ has: page.getByRole("link", { name: "Atlas in two volumes" }) });
  await expect(row).toContainText("Waits for you");
  await expect(row).toContainText("Which thread for the atlas?");

  await page.setViewportSize({ width: 320, height: 700 });
  await open(page, `plans/p/${atlas}`);
  await expect(page.getByText("1 ticket waits for your answer or review.")).toBeVisible();
  const why = page.locator("section").filter({ has: page.getByRole("heading", { name: "Why it is late" }) });
  await expect(why.getByRole("link", { name: "Choose what to leave out" })).toBeVisible();
  await why.getByRole("button", { name: "Keep the target" }).click();
  await expect(page.getByText("The target stays. You hear of it again if it gets much later.")).toBeVisible();
  await expect(why).toContainText("that the target stays.");
  await expect(why.getByRole("button", { name: "Keep the target" })).toHaveCount(0);
  // It is still late, and everyone sees it.
  await expect(why).toContainText("The target is Jan 15");
  await expect.poll(() => page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320);

  await why.getByRole("button", { name: "Move the target" }).click();
  const move = page.getByRole("dialog", { name: "Move the target" });
  await move.getByLabel("Target date").fill("2031-05-01");
  await move.getByRole("button", { name: "Move the target" }).click();
  await expect(why).toHaveCount(0);
  await expect(page.getByText("that the target stays.")).toHaveCount(0);
});
