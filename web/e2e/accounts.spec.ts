import { expect, say, test } from "./film";
import { Keys, codeFor, mail, signUp } from "./person";

test("a person signs up with a passkey, creates an organization, and a colleague joins by invitation @film", async ({ page }) => {
  await Keys.on(page);
  await page.goto("/");
  await say(page, "Ana is new. She shows that her email address is hers, and her device makes a passkey.");
  await signUp(page, "Ana Ruiz", "ana@example.com");

  await say(page, "One account opens every organization she belongs to. She creates two.");
  for (const name of ["Harbour Lights", "Night Shift"]) {
    await page.getByRole("button", { name: "New organization" }).click();
    await page.getByRole("textbox", { name: "Name", exact: true }).fill(name);
    await page.getByRole("button", { name: "Create organization" }).click();
    await expect(page.getByRole("link", { name })).toBeVisible();
  }
  await page.screenshot({ path: "../evidence-out/accounts-organizations.png" });
  await page.getByRole("link", { name: "Harbour Lights" }).click();
  await expect(page.getByRole("navigation", { name: "Areas" }).first()).toBeVisible();
  await say(page, "She moves between them without signing in again.");
  await page.getByRole("button", { name: /Harbour Lights/ }).click();
  await page.getByRole("menuitem", { name: /Night Shift/ }).click();
  await expect(page).toHaveURL(/\/night-shift\//);
  await expect(page.getByRole("button", { name: /Night Shift/ })).toBeVisible();

  const answer = await page.request.post("/api/harbour-lights/access.invite", { data: { email: "ben@example.com" } });
  expect(answer.ok()).toBe(true);
  const invitation = await mail("ben@example.com", /invited you/);
  const link = /http\S+\/join\/\S+/.exec(invitation.body)?.[0] ?? "";

  await page.context().clearCookies();
  await page.goto(link);
  await say(page, "Ben opens the invitation Ana sent to his email. He has no account yet, so he creates one.");
  await signUp(page, "Ben Okafor", "ben@example.com");
  await page.getByRole("button", { name: "Join harbour-lights" }).click();
  await expect(page).toHaveURL(/\/harbour-lights\//);
  await page.getByRole("link", { name: "Members" }).first().click();
  await expect(page.getByText("Ben Okafor").first()).toBeVisible();
  await expect(page.getByText("Ana Ruiz").first()).toBeVisible();
  await say(page, "He is in. Ana's other organization stays closed to him.");
  await page.goto("/night-shift/");
  await expect(page.getByText("You are not in this organization")).toBeVisible();
});

test("a person signs a lost laptop out, and gets the account back after losing everything @film", async ({ page, browser }) => {
  const keys = await Keys.on(page);
  await page.goto("/");
  await say(page, "Cleo signs up, and keeps the recovery code.");
  const code = await signUp(page, "Cleo Park", "cleo@example.com");

  // The same account, on a laptop that gets lost.
  const lost = await browser.newContext({ userAgent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36" });
  const laptop = await lost.newPage();
  await keys.copyTo(await Keys.on(laptop));
  await laptop.goto("/");
  await laptop.getByRole("button", { name: "Sign in with a passkey" }).click();
  await expect(laptop.getByRole("heading", { name: "Your organizations" })).toBeVisible();

  await page.getByRole("link", { name: "Devices" }).click();
  await say(page, "Her laptop was left on a train. She signs it out from here, at once.");
  await page.screenshot({ path: "../evidence-out/accounts-devices.png" });
  await page.getByRole("listitem").filter({ hasText: "Windows" }).getByRole("button", { name: "Sign out" }).click();
  await page.getByRole("alertdialog").getByRole("button", { name: "Sign out" }).click();
  await expect(page.locator(".row")).toHaveCount(1);
  await laptop.reload();
  await expect(laptop.getByRole("button", { name: "Sign in with a passkey" })).toBeVisible();

  await page.getByRole("link", { name: "Signing in" }).click();
  await say(page, "Losing every device is not the end. She starts again in a new browser, without her passkey.");
  await keys.lose();
  await page.context().clearCookies();
  await page.goto("/account");
  await page.getByRole("button", { name: "I cannot sign in" }).click();
  await page.getByLabel("Email address").fill("cleo@example.com");
  await page.getByRole("button", { name: "Send me a code" }).click();
  await page.getByLabel("Code from the email").fill(await codeFor("cleo@example.com"));
  await page.getByRole("button", { name: "Continue" }).click();
  await say(page, "Her email alone is not enough. It takes the recovery code, or days of waiting that she could stop.");
  await page.getByLabel("Recovery code").fill(code);
  await page.getByRole("button", { name: "Continue" }).click();
  await page.getByRole("button", { name: "Create a passkey" }).click();
  await expect(page.locator(".copyable code")).not.toHaveText(code);
  await page.getByRole("button", { name: "I have kept it" }).click();
  await page.getByRole("link", { name: "Devices" }).click();
  await say(page, "She is back. Every other device was signed out, and the old code no longer works.");
  await expect(page.locator(".row")).toHaveCount(1);
  await expect(page.getByText("This device")).toBeVisible();
  await lost.close();
});
