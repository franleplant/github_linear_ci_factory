import { createHash, randomBytes } from "node:crypto";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import AxeBuilder from "@axe-core/playwright";
import { expect, look, say, test } from "./film";
import { Agent, org, signInHere } from "./product";
import { fits } from "./views";

// Other scripts may have made it already.
test.beforeAll(async ({ request }) => void (await Agent.owner(request).use("access_create_team", { name: "Core", handle: "core" }).catch(() => undefined)));

test("a person connects a program with less access than their own, and disconnects it", { tag: "@film" }, async ({ page, request, baseURL }) => {
  const mark = randomBytes(3).toString("hex");
  const name = `Helper ${mark}`;
  // A program on this machine, which knows only the address of MCP.
  const came: URL[] = [];
  const program = createServer((q, r) => {
    const to = new URL(q.url ?? "/", "http://127.0.0.1");
    if (to.pathname === "/back") came.push(to);
    r.writeHead(200, { "content-type": "text/html" }).end(`<title>${name}</title><body style="font:20px system-ui;padding:3rem"><h1>${name}</h1><p>Thank you. You can close this page.</p>`);
  });
  await new Promise<void>((ready) => program.listen(0, "127.0.0.1", ready));
  const back = `http://127.0.0.1:${(program.address() as AddressInfo).port}/back`;
  const ask = (path: string, form: Record<string, string>) => request.post(path, { form });
  const use = (token: string, tool: string, input: object) =>
    request.post(`/mcp/${org}`, {
      headers: { authorization: `Bearer ${token}`, "mcp-protocol-version": "2026-07-28", "mcp-method": "tools/call", "mcp-name": tool },
      data: { jsonrpc: "2.0", id: 1, method: "tools/call", params: { _meta: { "io.modelcontextprotocol/protocolVersion": "2026-07-28", "io.modelcontextprotocol/clientCapabilities": {} }, name: tool, arguments: input } },
    });
  try {
    const refused = await request.post(`/mcp/${org}`, { data: { jsonrpc: "2.0", id: 1, method: "ping" } });
    expect(refused.status()).toBe(401);
    const resource = /resource_metadata="([^"]+)"/.exec(refused.headers()["www-authenticate"] ?? "")?.[1] ?? "";
    const issuer = (await (await request.get(resource)).json()).authorization_servers[0];
    const server = await (await request.get(issuer.replace("/oauth/", "/.well-known/oauth-authorization-server/oauth/"))).json();
    const { client_id } = await (await request.post(server.registration_endpoint, { data: { client_name: name, redirect_uris: [back] } })).json();
    const start = async (state: string) => {
      const verifier = randomBytes(32).toString("base64url");
      const query = new URLSearchParams({
        response_type: "code",
        client_id,
        redirect_uri: back,
        code_challenge: createHash("sha256").update(verifier).digest("base64url"),
        code_challenge_method: "S256",
        scope: "write",
        state,
      });
      await page.goto(`${server.authorization_endpoint}?${query}`);
      return verifier;
    };

    await start("first");
    await say(page, "Sam gave a new program the address of this organization. It sends Sam here first.");
    await signInHere(page);
    await expect(page.getByText(`${name} asks to act for you in ${org}.`)).toBeVisible();
    await expect(page.getByText("nobody can check what it calls itself")).toBeVisible();
    for (const colorScheme of ["light", "dark"] as const) {
      await page.emulateMedia({ colorScheme });
      // Colors change over a moment, and halfway they have no contrast.
      await page.evaluate(() => Promise.allSettled(document.getAnimations().map((a) => a.finished)));
      expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
    }
    await page.emulateMedia({ colorScheme: "light" });
    await page.setViewportSize({ width: 320, height: 640 });
    await fits(page, "deciding about a program, at 320");
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.getByLabel("What it can do").focus();
    await page.evaluate(() => Promise.allSettled(document.getAnimations().map((a) => a.finished)));
    await page.screenshot({ path: "../evidence-out/your-programs.png" });
    await say(page, "Sam can say no, and the program learns only that.");
    await page.getByRole("button", { name: "Do not allow" }).click();
    await expect(page.getByRole("heading", { name })).toBeVisible();
    expect(came[0]?.searchParams.get("error")).toBe("access_denied");
    expect(came[0]?.searchParams.get("code")).toBeNull();

    await say(page, "It asks again. This time Sam lets it only read, for a week.");
    const verifier = await start("second");
    await page.getByLabel("What it can do").selectOption({ label: "Only read" });
    await page.getByLabel("For how long").selectOption({ label: "One week" });
    await page.getByRole("button", { name: "Allow", exact: true }).click();
    await expect(page.getByRole("heading", { name })).toBeVisible();
    const answer = came[1]?.searchParams;
    expect([answer?.get("state"), answer?.get("iss")]).toEqual(["second", issuer]);
    const form = { grant_type: "authorization_code", code: answer?.get("code") ?? "", client_id, redirect_uri: back, code_verifier: verifier };
    const given = await (await ask(server.token_endpoint, form)).json();
    expect(given.scope).toBe("read");
    expect((await (await use(given.access_token, "tickets_list", { team: "core" })).json()).result.isError).toBe(false);
    const change = await (await use(given.access_token, "access_create_team", { name: "Mine", handle: `mine-${mark}` })).json();
    expect(change.result.isError).toBe(true);

    await page.goto(new URL(`/${org}/programs`, baseURL).href);
    const row = page.getByRole("list", { name: "Connected programs" }).getByRole("listitem").filter({ hasText: name });
    await expect(row).toContainText("Only read");
    await expect(row).toContainText("Used");
    await say(page, "Every program that acts for Sam is here, with what it can do and when it was last used.");
    await look(page);
    await say(page, "Disconnecting it works at once.");
    await row.getByRole("button", { name: "Disconnect" }).click();
    await page.getByRole("alertdialog").getByRole("button", { name: "Disconnect" }).click();
    await expect(row).toHaveCount(0);
    expect((await use(given.access_token, "tickets_list", { team: "core" })).status()).toBe(401);

    await say(page, "Administrators decide for everyone which programs can be connected at all.");
    await page.getByRole("link", { name: "Everyone's" }).click();
    await page.getByRole("button", { name: "Change" }).click();
    await page.getByLabel("Programs on people's own machines").uncheck();
    await page.getByRole("button", { name: "Save" }).click();
    await expect(page.getByText("Programs on people's own machines cannot be connected.")).toBeVisible();
    await start("third");
    await expect(page.getByText("This program cannot be connected")).toBeVisible();
    await expect(page.getByRole("button", { name: "Allow", exact: true })).toHaveCount(0);
    await look(page);
  } finally {
    program.close();
  }
});
