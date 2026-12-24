import { createHash, randomBytes } from "node:crypto";
import AxeBuilder from "@axe-core/playwright";
import { expect, look, say, test } from "./film";
import { Keys, signUp } from "./person";
import { fits } from "./views";

test("an agent asks for what only a person may do, and the person sees it and confirms it", { tag: "@film" }, async ({ page, request }) => {
  await Keys.on(page);
  await page.goto("/account");
  await say(page, "Noor owns an organization, and has an agent set up single sign-on for it.");
  await signUp(page, "Noor Haddad", "noor@tern.example");
  await page.getByRole("button", { name: "New organization" }).click();
  await page.getByRole("textbox", { name: "Name", exact: true }).fill("Tern Works");
  await page.getByRole("button", { name: "Create organization" }).click();
  await expect(page.getByRole("link", { name: "Tern Works" })).toBeVisible();
  const token = randomBytes(32).toString("hex");
  const hash = createHash("sha256").update(token).digest("hex");
  expect((await page.request.post("/api/v1/tern-works/access.add_token", { data: { name: "Setup agent", hash } })).ok()).toBe(true);

  const provider = { oidc: { issuer: "https://sign-in.tern.example", client: "plumbline" } };
  const use = async () => {
    const response = await request.post("/mcp/tern-works", {
      headers: { authorization: `Bearer ${token}`, "mcp-protocol-version": "2026-07-28", "mcp-method": "tools/call", "mcp-name": "access_set_single_sign_on" },
      data: {
        jsonrpc: "2.0",
        id: 1,
        method: "tools/call",
        params: {
          _meta: { "io.modelcontextprotocol/protocolVersion": "2026-07-28", "io.modelcontextprotocol/clientCapabilities": {} },
          name: "access_set_single_sign_on",
          arguments: { provider, joins: true, _request: { key: "set-up-sign-in" } },
        },
      },
    });
    const { result } = await response.json();
    return { refused: result.isError as boolean, said: JSON.parse(result.content[0].text) };
  };
  const asked = await use();
  expect([asked.refused, asked.said.code]).toEqual([true, "needs_person"]);

  await page.goto(asked.said.link);
  await expect(page.getByRole("heading", { name: "Set up single sign-on" })).toBeVisible();
  await say(page, "It decides who is let in as whom, so the agent may not do it alone. It gives Noor a link to a page that shows exactly what it asks for.");
  await expect(page.getByText("https://sign-in.tern.example")).toBeVisible();
  for (const colorScheme of ["light", "dark"] as const) {
    await page.emulateMedia({ colorScheme });
    await page.evaluate(() => Promise.allSettled(document.getAnimations().map((a) => a.finished)));
    expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
  }
  await page.emulateMedia({ colorScheme: "light" });
  await page.setViewportSize({ width: 320, height: 640 });
  await fits(page, "confirming a request, at 320");
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.screenshot({ path: "../evidence-out/confirm.png" });
  await page.getByRole("button", { name: "Set up single sign-on" }).click();
  const sure = page.getByRole("alertdialog");
  await expect(sure.getByText("Lets members sign in through an identity provider")).toBeVisible();
  await look(page);
  await sure.getByRole("button", { name: "Set up single sign-on" }).click();
  await expect(page.getByText("Whoever asked can go on.")).toBeVisible();

  await say(page, "The agent asks again with the same key, and learns what came of it.");
  const after = await use();
  expect([after.refused, after.said.provider]).toEqual([false, provider]);
  await page.goto("/tern-works/organization/signing-in");
  await expect(page.getByText("https://sign-in.tern.example")).toBeVisible();

  // A link that lost its end says so, and does nothing.
  await page.goto("/tern-works/confirm/access.set_single_sign_on#eyJpbn");
  await expect(page.getByText("This link is not complete")).toBeVisible();
});
