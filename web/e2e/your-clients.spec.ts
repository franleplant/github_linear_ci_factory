// The libraries that common agent programs are built on, and the official test suite, against the
// real server (MCP-14). Nothing here is ours but the server.
import { execFile } from "node:child_process";
import { createServer, request as ask } from "node:http";
import type { AddressInfo } from "node:net";
import { promisify } from "node:util";
import * as newer from "@modelcontextprotocol/client";
import { UnauthorizedError } from "@modelcontextprotocol/sdk/client/auth.js";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StreamableHTTPClientTransport } from "@modelcontextprotocol/sdk/client/streamableHttp.js";
import type { Page } from "@playwright/test";
import { expect, test } from "./film";
import { Agent, org, signIn } from "./product";

// Other scripts may have made it already.
test.beforeAll(async ({ request }) => void (await Agent.owner(request).use("access_create_team", { name: "Core", handle: "core" }).catch(() => undefined)));

const address = (base: string | undefined, areas = "") => new URL(`/mcp/${org}${areas}`, base);

/** What such a program keeps for one person, here only in memory. */
class Kept {
  redirectUrl = "http://127.0.0.1:9/back";
  clientMetadata = { client_name: "Common client", redirect_uris: [this.redirectUrl] };
  client: any;
  given: any;
  verifier = "";
  sentTo: URL | undefined;
  clientInformation = () => this.client;
  saveClientInformation = (c: unknown) => void (this.client = c);
  tokens = () => this.given;
  saveTokens = (t: unknown) => void (this.given = t);
  redirectToAuthorization = (to: URL) => void (this.sentTo = to);
  saveCodeVerifier = (v: string) => void (this.verifier = v);
  codeVerifier = () => this.verifier;
}

/** The person decides in the browser, and the program gets its answer. */
async function allow(page: Page, kept: Kept): Promise<URLSearchParams> {
  const back = page.waitForRequest((r) => r.url().startsWith(kept.redirectUrl));
  await page.goto(kept.sentTo?.href ?? "");
  await page.getByRole("button", { name: "Allow", exact: true }).click();
  return new URL((await back).url()).searchParams;
}

type Tried = { listTools: () => Promise<{ tools: { name: string }[] }>; callTool: (c: { name: string; arguments: Record<string, unknown> }) => Promise<any>; close: () => Promise<void> };
async function works(client: Tried): Promise<void> {
  const { tools } = await client.listTools();
  // The tools of everyday work, and the way to all others.
  const names = tools.map((x) => x.name);
  expect(names).toEqual(expect.arrayContaining(["tickets_create", "find_tools", "use_tool"]));
  expect(names).not.toContain("tickets_history");
  const made = await client.callTool({ name: "tickets_create", arguments: { team: "core", title: "From a common client" } });
  expect(made.isError ?? false).toBe(false);
  // One that answers with a list, which the older version can only give as text.
  const asked = { name: "tickets_history", arguments: { ticket: made.structuredContent.id } };
  const past = await client.callTool({ name: "use_tool", arguments: asked });
  expect(past.content[0].text).toContain("ticket.created");
  await client.close();
}

test("a program built on the older library connects by itself, with its person's consent", async ({ page, baseURL }) => {
  await signIn(page);
  const kept = new Kept();
  const line = () => new StreamableHTTPClientTransport(address(baseURL), { authProvider: kept });
  const first = line();
  await expect(new Client({ name: "older", version: "1" }).connect(first)).rejects.toThrow(UnauthorizedError);
  await first.finishAuth((await allow(page, kept)).get("code") ?? "");
  const client = new Client({ name: "older", version: "1" });
  await client.connect(line());
  await works(client as unknown as Tried);
  // Its access token is lost, and it gets the next one without its person.
  kept.sentTo = undefined;
  kept.given = { ...kept.given, access_token: "ended" };
  const again = new Client({ name: "older", version: "1" });
  await again.connect(line());
  await works(again as unknown as Tried);
  expect(kept.sentTo).toBeUndefined();
});

test("a program built on the newer library does too", async ({ page, baseURL }) => {
  await signIn(page);
  const kept = new Kept();
  const line = () => new newer.StreamableHTTPClientTransport(address(baseURL), { authProvider: kept });
  const make = () => new newer.Client({ name: "newer", version: "1" }, { versionNegotiation: { mode: "auto" } });
  const first = line();
  await expect(make().connect(first)).rejects.toThrow(newer.UnauthorizedError);
  await first.finishAuth(await allow(page, kept));
  const client = make();
  await client.connect(line());
  expect(client.getNegotiatedProtocolVersion()).toBe("2026-07-28");
  await works(client as unknown as Tried);
});

/** What the official suite can check on any server. The rest looks for tools only its own example has. */
const scenarios = {
  "2025-11-25": ["server-initialize", "ping", "tools-list", "resources-list", "dns-rebinding-protection"],
  "2026-07-28": ["tools-list", "resources-list", "sep-2164-resource-not-found", "dns-rebinding-protection", "http-header-validation", "server-sse-multiple-streams"],
};
test("the official test suite finds nothing wrong", async ({ baseURL }) => {
  // It cannot send an access token, so this adds one on the way.
  const to = new URL(baseURL ?? "");
  const between = createServer((q, r) => {
    const headers = { authorization: `Bearer ${process.env.E2E_TOKEN}`, ...q.headers };
    const on = ask({ host: to.hostname, port: to.port, path: q.url, method: q.method, headers }, (a) => a.pipe(r.writeHead(a.statusCode ?? 502, a.headers)));
    on.on("error", () => r.destroy());
    r.on("close", () => on.destroy());
    q.pipe(on);
  });
  await new Promise<void>((ready) => between.listen(0, "127.0.0.1", ready));
  const url = `http://127.0.0.1:${(between.address() as AddressInfo).port}/mcp/${org}`;
  try {
    const all = Object.entries(scenarios).flatMap(([version, names]) => names.map((name) => ({ version, name })));
    const said = await Promise.all(
      all.map(async ({ version, name }) => {
        const args = ["node_modules/@modelcontextprotocol/conformance/dist/index.js", "server", "--url", url, "--spec-version", version, "--scenario", name];
        const done = await promisify(execFile)(process.execPath, args).catch((e: { stdout: string; stderr: string }) => e);
        return `${version} ${name}: ${/Passed: .*$/m.exec(done.stdout)?.[0] ?? done.stdout + done.stderr}`;
      }),
    );
    console.log(said.join("\n"));
    for (const line of said) expect.soft(line).toMatch(/ 0 failed/);
  } finally {
    between.close();
  }
});
