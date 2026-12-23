// What a recording needs: signing in, and an agent that works only through MCP.
import { createHash, randomBytes } from "node:crypto";
import { type APIRequestContext, type Page, expect } from "@playwright/test";

export const org = process.env.E2E_ORG ?? "acme";
const owner = process.env.E2E_TOKEN ?? "";

/** Opens an address inside the organization, such as `tickets/open`. */
export const open = (page: Page, path: string) => page.goto(`/${org}/${path}`);

export async function signIn(page: Page): Promise<void> {
  await page.goto("/");
  await page.getByLabel("Organization").fill(org);
  await page.getByLabel("Access token").fill(owner);
  await page.getByRole("button", { name: "Sign in" }).click();
  await expect(page.getByRole("navigation", { name: "Areas" }).filter({ visible: true })).toBeVisible();
}

export class Agent {
  private readonly request: APIRequestContext;
  private readonly token: string;
  private constructor(request: APIRequestContext, token: string) {
    this.request = request;
    this.token = token;
  }

  /** The owner, through MCP. */
  static owner(request: APIRequestContext): Agent {
    return new Agent(request, owner);
  }

  /** Adds an agent sponsored by the owner, with write access to a team, all through MCP. */
  static async join(request: APIRequestContext, name: string, team: string): Promise<Agent> {
    const boss = new Agent(request, owner);
    const member = await boss.use("access_add_member", { name, kind: "agent" });
    await boss.use("access_give", { place: `team:${team}`, to: { member: member.id }, level: "write" });
    const token = randomBytes(32).toString("hex");
    const hash = createHash("sha256").update(token).digest("hex");
    await boss.use("access_add_token", { name: "e2e", hash, member: member.id });
    return new Agent(request, token);
  }

  async use(tool: string, input: object): Promise<any> {
    const response = await this.request.post(`/mcp/${org}`, {
      headers: { authorization: `Bearer ${this.token}`, "mcp-method": "tools/call", "mcp-name": tool },
      data: {
        jsonrpc: "2.0",
        id: 1,
        method: "tools/call",
        params: { _meta: { "io.modelcontextprotocol/protocolVersion": "2026-07-28" }, name: tool, arguments: input },
      },
    });
    const { result, error } = await response.json();
    if (error || result.isError) throw new Error(error?.message ?? result.content[0].text);
    return result.structuredContent;
  }
}
