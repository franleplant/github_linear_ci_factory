// What a recording needs: signing in, and an agent that works only through MCP.
import { createHash, randomBytes } from "node:crypto";
import type { APIRequestContext, Page } from "@playwright/test";
import { expect, say } from "./film";
import { Keys, mail, signUp } from "./person";

export const org = process.env.E2E_ORG ?? "acme";
const owner = process.env.E2E_TOKEN ?? "";

/** Opens an address inside the organization, such as `tickets/open`. */
export const open = (page: Page, path: string) => page.goto(`/${org}/${path}`);

/** Goes to an area the way a person finds one that the menu does not show: through the page More. */
export async function goTo(page: Page, name: string): Promise<void> {
  await page.getByRole("navigation", { name: "Main screens" }).filter({ visible: true }).getByRole("link", { name: "More" }).click();
  await page.locator("#main .everything").getByRole("link", { name, exact: true }).click();
}

export const signIn = (page: Page) => signInTo(page, org, owner);
/** An organization that nobody has put anything in. */
export const signInToEmpty = (page: Page) => signInTo(page, "empty", process.env.E2E_EMPTY_TOKEN ?? "");

/** The same on whatever page asked for it, which is there afterwards. */
export const signInHere = (page: Page) => enter(page, org, owner);

async function signInTo(page: Page, name: string, token: string): Promise<void> {
  await page.goto("/");
  await enter(page, name, token);
}
async function enter(page: Page, name: string, token: string): Promise<void> {
  await say(page, "Signing in.");
  await page.getByRole("button", { name: "Use an access token" }).click();
  await page.getByLabel("Organization").fill(name);
  await page.getByLabel("Access token").fill(token);
  await page.getByRole("button", { name: "Sign in", exact: true }).click();
  await expect(page.getByRole("navigation", { name: "Main screens" }).filter({ visible: true })).toBeVisible();
}

export class Agent {
  private readonly request: APIRequestContext;
  readonly token: string;
  /** Who it is, where the script made it. */
  readonly id: string;
  private constructor(request: APIRequestContext, token: string, id = "") {
    this.request = request;
    this.token = token;
    this.id = id;
  }

  /** The organization's owner, through an access token. */
  static owner(request: APIRequestContext): Agent {
    return new Agent(request, owner);
  }

  /** Uploads a file and gives its identifier. */
  async upload(name: string, bytes: Buffer): Promise<string> {
    const response = await this.request.post(`/files/${org}?name=${encodeURIComponent(name)}`, {
      headers: { authorization: `Bearer ${this.token}`, "content-type": "application/octet-stream" },
      data: bytes,
    });
    if (!response.ok()) throw new Error(await response.text());
    return (await response.json()).id;
  }

  /** Adds an agent sponsored by the owner, with write access to a team, all through MCP. */
  static async join(request: APIRequestContext, name: string, team: string): Promise<Agent> {
    return Agent.at(request, name, `team:${team}`);
  }
  /** The same for any place, such as `repo:k3f9`. */
  static async at(request: APIRequestContext, name: string, place: string): Promise<Agent> {
    const boss = new Agent(request, owner);
    const member = await boss.use("access_add_member", { name, kind: "agent" });
    await boss.use("access_give", { place, to: { member: member.id }, level: "write" });
    const token = randomBytes(32).toString("hex");
    const hash = createHash("sha256").update(token).digest("hex");
    await boss.use("access_add_token", { name: "e2e", hash, member: member.id });
    return new Agent(request, token, member.id);
  }

  async use(tool: string, input: object): Promise<any> {
    const response = await this.request.post(`/mcp/${org}`, {
      headers: {
        authorization: `Bearer ${this.token}`,
        "mcp-protocol-version": "2026-07-28",
        "mcp-method": "tools/call",
        "mcp-name": tool,
      },
      data: {
        jsonrpc: "2.0",
        id: 1,
        method: "tools/call",
        params: { _meta: { "io.modelcontextprotocol/protocolVersion": "2026-07-28", "io.modelcontextprotocol/clientCapabilities": {} }, name: tool, arguments: input },
      },
    });
    const { result, error } = await response.json();
    if (error || result.isError) throw new Error(error?.message ?? result.content[0].text);
    return result.structuredContent;
  }
}

/** A second person, at another screen: invited by email, joins, and may write in a team. */
export async function joinAs(page: Page, request: APIRequestContext, name: string, team: string): Promise<void> {
  const boss = Agent.owner(request);
  const email = `${name.toLowerCase()}@example.com`;
  await boss.use("access_invite", { email });
  const link = /http\S+\/join\/\S+/.exec((await mail(email, /invited you/)).body)?.[0] ?? "";
  await Keys.on(page);
  await page.goto(link);
  await signUp(page, name, email);
  await page.getByRole("button", { name: `Join ${org}` }).click();
  await expect(page.getByRole("navigation", { name: "Main screens" }).filter({ visible: true })).toBeVisible();
  const { items } = await boss.use("access_members", {});
  const member = items.find((m: { name: string }) => m.name === name);
  await boss.use("access_give", { place: `team:${team}`, to: { member: member.id }, level: "write" });
}
