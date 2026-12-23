// What a person does away from their desk, on a phone and with a finger (QUAL-7).
import { expect, test } from "./film";
import { Agent, open, signIn } from "./product";

test.use({ viewport: { width: 390, height: 664 }, hasTouch: true, isMobile: true, video: "off" });

test("a person sorts what came in from a phone", async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Garden", handle: "garden" }).catch(() => undefined);
  await boss.use("access_create_team", { name: "Fence", handle: "fence" }).catch(() => undefined);
  await boss.use("access_give", { place: "team:garden", to: "everyone", level: "read" }).catch(() => undefined);
  // Who works in another team can ask this one for something, and it waits until someone decides.
  const ida = await Agent.join(request, "Ida", "fence");
  for (const title of ["Water the roses", "Paint the gate", "Move the shed"]) await ida.use("tickets_create", { team: "garden", title, unrelated: true });

  await signIn(page);
  await open(page, "tickets/garden/ready");
  const tabs = page.getByRole("navigation", { name: "Tickets" });
  await tabs.getByRole("link", { name: "Triage" }).tap();
  const one = (title: string) => page.getByRole("list", { name: "Triage" }).locator(":scope > li").filter({ hasText: title });
  await expect(one("Water the roses")).toBeVisible();
  await page.screenshot({ path: "../evidence-out/phone-triage.png" });
  await one("Water the roses").getByRole("button", { name: "Accept" }).tap();
  await expect(one("Water the roses")).toHaveCount(0);
  await one("Move the shed").getByRole("button", { name: "Put in backlog" }).tap();
  await expect(one("Move the shed")).toHaveCount(0);
  await one("Paint the gate").getByRole("button", { name: "Decline" }).tap();
  await page.getByRole("textbox", { name: "Why it will not be done" }).fill("The gate goes next week.");
  await page.getByRole("dialog").getByRole("button", { name: "Decline" }).tap();
  await expect(page.getByText("Nothing to decide")).toBeVisible();

  await tabs.getByRole("link", { name: "Ready" }).tap();
  const row = page.getByRole("listitem").filter({ has: page.getByRole("link", { name: "Water the roses" }) });
  await expect(row).toBeVisible();
  await expect(page.getByRole("link", { name: "Move the shed" })).toHaveCount(0);
  // The box, the id and the name share the first line.
  const [box, name] = await Promise.all([row.getByRole("checkbox").boundingBox(), row.getByRole("link").boundingBox()]);
  expect(Math.abs((box?.y ?? 0) - (name?.y ?? 99))).toBeLessThan(16);
  await page.screenshot({ path: "../evidence-out/phone-ready.png" });

  // The open tab is in sight, also when it is one of the last.
  await open(page, "tickets/garden/workflow");
  await expect(tabs.getByRole("link", { name: "Workflow" })).toBeInViewport({ ratio: 0.95 });
});
