// What a recording needs: signing in, and an agent that works only through MCP.
import { createHash, randomBytes } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { type APIRequestContext, type Cookie, type Page, chromium } from "@playwright/test";
import { expect, say, test } from "./film";
import { Keys, type Passkey, mail, member, signUp } from "./person";

export const org = process.env.E2E_ORG ?? "acme";
const owner = process.env.E2E_TOKEN ?? "";

/** Opens an address inside the organization, such as `tickets/open`. */
export const open = (page: Page, path: string) => page.goto(`/${org}/${path}`);

/** Goes to an area the way a person finds one that the menu does not show: through the page More. */
export async function goTo(page: Page, name: string): Promise<void> {
  const menu = page.getByRole("navigation", { name: "Main screens" }).filter({ visible: true });
  await expect(menu.getByRole("link", { name: "More" })).toBeVisible();
  // Its number may stand beside a name in the menu.
  const there = menu.getByRole("link").filter({ has: page.getByText(name, { exact: true }) });
  if ((await there.count()) > 0) return void (await there.click());
  await menu.getByRole("link", { name: "More" }).click();
  await page.locator("#main .everything").getByRole("link", { name, exact: true }).click();
}

/** Goes back from what was opened in the inbox to its list. */
export async function toInbox(page: Page): Promise<void> {
  await page.getByRole("navigation", { name: "Main screens" }).filter({ visible: true }).getByRole("link", { name: /^Inbox/ }).click();
  await expect(page.getByRole("heading", { name: "Inbox", level: 1 })).toBeVisible();
}

/** Presses the page that someone came through, on the edge that it folded into. */
export const backTo = (page: Page, name: string) => page.getByRole("navigation", { name: "Where you came from" }).getByRole("button", { name }).click();

/** An organization that nobody has put anything in. */
export const EMPTY = "empty";

/** Sam, who set this Plumbline up: the passkey, when it was kept, and a browser that is signed in. */
type Owner = { passkey: Passkey; kept: number; cookies: Cookie[] };
const ownerAt = `${process.env.MAIL_DIR ?? ""}/../owner.json`;
/** How Sam signed in last. A decision about a rule needs a sign-in of the last minutes. */
const lately = `${process.env.MAIL_DIR ?? ""}/../lately.json`;
export async function keepOwner(page: Page): Promise<void> {
  const [passkey] = await (await Keys.on(page)).all();
  if (!passkey) throw new Error("Sam has no passkey.");
  const sam: Owner = { passkey, kept: Date.now(), cookies: await page.context().cookies() };
  writeFileSync(ownerAt, JSON.stringify(sam));
  writeFileSync(lately, JSON.stringify(sam.cookies));
}

/** Signs in as Sam, the way a person does, at an address inside the organization. */
export const signIn = (page: Page, path = "") => signInTo(page, org, path);
export const signInToEmpty = (page: Page) => signInTo(page, EMPTY);

/** The same on whatever page asked for it, which is there afterwards. Only for scripts that run by themselves. */
export async function signInHere(page: Page): Promise<void> {
  await bringPasskey(page);
  await usePasskey(page);
}

async function signInTo(page: Page, name: string, path = ""): Promise<void> {
  // A passkey counts how often it was used, so scripts that run at the same time cannot share one,
  // and only Chromium has pretend passkeys. The others get a browser where Sam is signed in already.
  const alone = ["scripts", "journeys", "tour", "day", "monday"].includes(test.info().project.name);
  if (alone) await bringPasskey(page);
  else await page.context().addCookies(test.info().project.name === "engine" ? await signedIn(name) : sam().cookies);
  await page.goto(`/${name}/${path}`);
  if (alone) await usePasskey(page);
  await expect(page.getByRole("navigation", { name: "Main screens" }).filter({ visible: true })).toBeVisible();
  if (alone) writeFileSync(lately, JSON.stringify(await page.context().cookies()));
}
/** Sam signs in with a passkey in Chromium, for a script in another browser that does what asks for a sign-in of the last minutes. */
async function signedIn(name: string): Promise<Cookie[]> {
  const chrome = await chromium.launch({ channel: "chromium" });
  try {
    const there = await chrome.newPage({ baseURL: process.env.E2E_URL ?? "" });
    await bringPasskey(there);
    await there.goto(`/${name}/`);
    await usePasskey(there);
    await expect(there.getByRole("navigation", { name: "Main screens" }).filter({ visible: true })).toBeVisible();
    const cookies = await there.context().cookies();
    writeFileSync(lately, JSON.stringify(cookies));
    return cookies;
  } finally {
    await chrome.close();
  }
}
const sam = () => JSON.parse(readFileSync(ownerAt, "utf8")) as Owner;
async function bringPasskey(page: Page): Promise<void> {
  const { passkey, kept } = sam();
  const keys = await Keys.on(page);
  // It was used since by other scripts. This is more often than all of them together.
  await keys.add({ ...passkey, signCount: passkey.signCount + Date.now() - kept });
}
async function usePasskey(page: Page): Promise<void> {
  await say(page, "Signing in with a passkey.");
  await page.getByRole("button", { name: "Sign in with a passkey" }).click();
}

/** Does what only a person may do, as Sam in a window of their own, so that it is not in the recording. */
export async function inPerson(page: Page, tool: string, input: object): Promise<void> {
  const window = await page.context().browser()?.newContext();
  if (!window) throw new Error("There is no browser to open another window in.");
  const sam = await window.newPage();
  await signIn(sam);
  const answer = await sam.request.post(`/api/v1/${org}/${tool.replace("_", ".")}`, { data: input });
  expect(answer.ok(), await answer.text()).toBe(true);
  await window.close();
}

/** The same without a window: what Sam decides on screen, for scripts that show something else. */
export async function asSam(request: APIRequestContext, tool: string, input: object): Promise<any> {
  const cookie = (JSON.parse(readFileSync(lately, "utf8")) as Cookie[]).map((c) => `${c.name}=${c.value}`).join("; ");
  const answer = await request.post(`/api/v1/${org}/${tool.includes(".") ? tool : tool.replace("_", ".")}`, { data: input, headers: { cookie } });
  expect(answer.ok(), await answer.text()).toBe(true);
  return answer.json();
}

export class Agent {
  private readonly request: APIRequestContext;
  /** Also its password for Git. */
  readonly token: string;
  /** Which member it is. */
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

  /** Adds an agent with write access to a team, all through MCP. The owner answers for it. */
  static async join(request: APIRequestContext, name: string, team: string, about = ""): Promise<Agent> {
    return Agent.at(request, name, `team:${team}`, about);
  }
  /** The same for any place, such as `repo:k3f9`. */
  static async at(request: APIRequestContext, name: string, place: string, about = ""): Promise<Agent> {
    const boss = new Agent(request, owner);
    const member = await boss.use("access_add_member", { name, kind: "agent", about });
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
    const answer = await response.json();
    const { result, error } = answer;
    if (!error && !result) throw new Error(`${tool}: ${JSON.stringify(answer)}`);
    if (error || result.isError) throw new Error(error?.message ?? result.content[0].text);
    return result.structuredContent;
  }
}

/** A second person, at another screen: invited by email, joins, and may write in a team if one is named. Answers with their identifier. */
export async function joinAs(page: Page, request: APIRequestContext, name: string, team?: string): Promise<string> {
  const boss = Agent.owner(request);
  // Other scripts may invite someone of the same name.
  const email = `${name.toLowerCase()}.${randomBytes(4).toString("hex")}@example.com`;
  const browser = page.context().browser();
  if (browser && browser.browserType().name() !== "chromium") {
    const { id, cookies } = await member(browser, name, email);
    await page.context().addCookies(cookies);
    await page.goto(`/${org}/`);
    if (team) await boss.use("access_give", { place: `team:${team}`, to: { member: id }, level: "write" });
    return id;
  }
  await boss.use("access_invite", { email });
  const link = /http\S+\/join\/\S+/.exec((await mail(email, /invited you/)).body)?.[0] ?? "";
  await Keys.on(page);
  await page.goto(link);
  await signUp(page, name, email);
  await expect(page.getByRole("navigation", { name: "Main screens" }).filter({ visible: true })).toBeVisible();
  const { output } = await (await page.request.post(`/api/v1/${org}/access.me`, { data: {} })).json();
  if (team) await boss.use("access_give", { place: `team:${team}`, to: { member: output.id }, level: "write" });
  return output.id;
}
