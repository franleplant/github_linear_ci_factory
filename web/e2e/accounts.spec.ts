import { goTo } from "./product";
import { expect, say, test } from "./film";
import { Keys, appCode, codeFor, mail, signUp } from "./person";
import { Provider } from "./provider";

test("a person signs up with a passkey, creates an organization, and a colleague joins by invitation", { tag: "@film" }, async ({ page }) => {
  await Keys.on(page);
  await page.goto("/");
  await say(page, "Ana is new. She shows that her email address is hers, and her device makes a passkey.");
  await signUp(page, "Ana Ruiz", "ana@example.com");

  await say(page, "One account opens every organization she belongs to. She creates two.");
  for (const name of ["Harbour Lights", "Night Shift"]) {
    if (name === "Night Shift") {
      await page.goto("/account");
      await page.getByRole("button", { name: "New organization" }).click();
    }
    await page.getByRole("textbox", { name: "Name", exact: true }).fill(name);
    await page.getByRole("button", { name: "Create organization" }).click();
    await expect(page.getByRole("navigation", { name: "Main screens" }).first()).toBeVisible();
  }
  await page.goto("/account");
  await expect(page.getByRole("link", { name: "Night Shift" })).toBeVisible();
  await page.screenshot({ path: "../evidence-out/accounts-organizations.png" });
  await page.getByRole("link", { name: "Harbour Lights" }).click();
  await expect(page.getByRole("navigation", { name: "Main screens" }).first()).toBeVisible();
  await say(page, "She moves between them without signing in again.");
  await page.getByRole("button", { name: /Harbour Lights/ }).click();
  await page.getByRole("menuitem", { name: /Night Shift/ }).click();
  await expect(page).toHaveURL(/\/night-shift\//);
  await expect(page.getByRole("button", { name: /Night Shift/ })).toBeVisible();

  const answer = await page.request.post("/api/v1/harbour-lights/access.invite", { data: { email: "ben@example.com" } });
  expect(answer.ok()).toBe(true);
  const invitation = await mail("ben@example.com", /invited you/);
  const link = /http\S+\/join\/\S+/.exec(invitation.body)?.[0] ?? "";

  await page.context().clearCookies();
  await page.goto(link);
  await say(page, "Ben opens the invitation Ana sent to his email. He has no account yet, so he creates one.");
  await signUp(page, "Ben Okafor", "ben@example.com");
  await page.getByRole("button", { name: "Join harbour-lights" }).click();
  await expect(page).toHaveURL(/\/harbour-lights\//);
  await goTo(page, "Members");
  await expect(page.getByText("Ben Okafor").first()).toBeVisible();
  await expect(page.getByText("Ana Ruiz").first()).toBeVisible();
  await say(page, "He is in. Ana's other organization stays closed to him.");
  await page.goto("/night-shift/");
  await expect(page.getByText("You are not in this organization")).toBeVisible();
});

test("a person signs a lost laptop out, and gets the account back after losing everything", { tag: "@film" }, async ({ page, browser }) => {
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

test("a password always goes with a code, and what matters asks for the person again", { tag: "@film" }, async ({ page }) => {
  await Keys.on(page);
  await page.goto("/account");
  await say(page, "Dina prefers a password. It always goes with a code from an app, because a password alone can be stolen.");
  await page.getByRole("button", { name: "Create an account" }).click();
  await page.getByLabel("Email address").fill("dina@example.com");
  await page.getByRole("button", { name: "Send me a code" }).click();
  await page.getByLabel("Code from the email").fill(await codeFor("dina@example.com"));
  await page.getByRole("button", { name: "Continue" }).click();
  await page.getByLabel("Name").fill("Dina Haddad");
  await page.getByRole("button", { name: "Use a password instead" }).click();
  const secret = (await page.locator(".copyable code").textContent()) ?? "";
  await page.screenshot({ path: "../evidence-out/accounts-password.png" });
  await page.getByLabel("New password").fill("lantern gravel seventeen");
  await page.getByLabel("Code the app shows now").fill(appCode(secret));
  await page.getByRole("button", { name: "Set password" }).click();
  await page.getByRole("button", { name: "I have kept it" }).click();
  await expect(page.getByRole("heading", { name: "Your organizations" })).toBeVisible();

  await page.getByRole("button", { name: "Sign out" }).click();
  await say(page, "Signing in takes both.");
  await page.getByRole("button", { name: "Use a password" }).click();
  await page.getByLabel("Email address").fill("dina@example.com");
  await page.getByLabel("Password", { exact: true }).fill("lantern gravel eighteen");
  await page.getByRole("button", { name: "Continue" }).click();
  await expect(page.getByRole("alert")).toContainText("is not right");
  await page.getByLabel("Password", { exact: true }).fill("lantern gravel seventeen");
  await page.getByRole("button", { name: "Continue" }).click();
  await page.getByLabel("Code from your app").fill(appCode(secret, 1));
  await page.getByRole("button", { name: "Continue" }).click();
  await expect(page.getByRole("heading", { name: "Your organizations" })).toBeVisible();

  await page.getByRole("link", { name: "Signing in" }).click();
  await say(page, "She adds a passkey, and removes the password. She is told by email of every such change.");
  await page.getByRole("button", { name: "Add passkey" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Create a passkey" }).click();
  await expect(page.getByRole("list", { name: "Passkeys" }).locator(".row")).toHaveCount(1);
  await page.getByRole("button", { name: "Remove password" }).click();
  await page.getByRole("alertdialog").getByRole("button", { name: "Remove password" }).click();
  await expect(page.getByText("Not set. You do not need one")).toBeVisible();
  await mail("dina@example.com", /password/i);

  // As if she had confirmed too long ago: the server's answer to whoever it is not sure of.
  await page.route("**/api/v1/-/account.delete", async (route) => {
    if (sure) return route.continue();
    await route.fulfill({ status: 403, json: { code: "needs_person", message: "A person has to confirm this in Plumbline with their own sign-in." } });
  });
  let sure = false;
  page.on("response", (r) => {
    if (r.url().endsWith("/auth/passkey/check") && r.ok()) sure = true;
  });
  await page.getByRole("link", { name: "You", exact: true }).click();
  await say(page, "Deleting the account cannot be undone, so an open browser is not enough. It asks for her again.");
  await page.getByRole("button", { name: "Delete your account" }).click();
  const confirm = page.getByRole("dialog", { name: "Confirm that it is you" });
  await expect(confirm).toBeVisible();
  await confirm.getByRole("button", { name: "Use a passkey" }).click();
  await expect(confirm).toHaveCount(0);
  await page.getByRole("alertdialog").getByRole("button", { name: "Delete your account" }).click();
  await expect(page.getByRole("button", { name: "Sign in with a passkey" })).toBeVisible({ timeout: 15_000 });
});

test("an organization brings its identity provider, and requires it", { tag: "@film" }, async ({ page }) => {
  const provider = await Provider.start();
  await Keys.on(page);
  await page.goto("/account");
  await say(page, "Olu owns an organization whose people already sign in with the company's identity provider.");
  await signUp(page, "Olu Adeyemi", "olu@example.com");
  await page.getByRole("textbox", { name: "Name", exact: true }).fill("Tidewater");
  await page.getByRole("button", { name: "Create organization" }).click();
  await goTo(page, "Organization");
  await page.getByRole("link", { name: "Signing in" }).click();
  await page.getByRole("button", { name: "Set up single sign-on" }).click();
  await page.getByLabel("Issuer").fill(provider.address);
  await page.getByLabel("Client ID").fill("plumbline");
  await page.getByLabel("Whoever the provider knows can join").check();
  await page.getByLabel("Members have to use it").check();
  await page.getByRole("dialog").getByRole("button", { name: "Save" }).click();
  await expect(page.getByText("Have to use it")).toBeVisible();
  await page.getByLabel("Client secret").fill(provider.secret);
  await page.getByRole("button", { name: "Set secret" }).click();
  await expect(page.getByText("One is set.")).toBeVisible();
  await page.screenshot({ path: "../evidence-out/accounts-single-sign-on.png" });

  await page.context().clearCookies();
  provider.person = { sub: "4711", name: "Mei Tan", email: "mei@tidewater.example" };
  await page.goto("/account");
  await say(page, "Mei starts today. She has never used Plumbline, and needs no new password.");
  await page.getByRole("button", { name: "Use single sign-on" }).click();
  await page.getByLabel("Organization").fill("tidewater");
  await page.getByRole("button", { name: "Continue to the provider" }).click();
  await expect(page.getByRole("heading", { name: "Company sign-in" })).toBeVisible();
  await page.getByRole("link", { name: "Continue as Mei Tan" }).click();
  await expect(page).toHaveURL(/\/tidewater\//);
  await goTo(page, "Members");
  await expect(page.locator(".row").filter({ hasText: "Mei Tan" })).toBeVisible();
  await say(page, "She is a member. The company's word opens this organization, and nothing else.");
  provider.stop();
});
