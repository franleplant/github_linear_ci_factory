// A person with an account of their own: their mail, and the passkeys of their devices.
import { createHmac, randomBytes } from "node:crypto";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { type Browser, type BrowserContext, type CDPSession, type Page, chromium, request } from "@playwright/test";
import { expect } from "./film";
import { Agent, org } from "./product";

const folder = process.env.MAIL_DIR ?? "";

/** The newest mail to an address whose subject fits. Waits for it, as a person would. */
export async function mail(to: string, subject: RegExp): Promise<{ subject: string; body: string }> {
  let found: { subject: string; body: string } | undefined;
  await expect(() => {
    const all = readdirSync(folder)
      .filter((f) => f.endsWith(".json"))
      // Their names count up.
      .sort()
      .map((f) => JSON.parse(readFileSync(join(folder, f), "utf8")) as { to: string; subject: string; body: string });
    found = all.filter((m) => m.to === to && subject.test(m.subject)).at(-1);
    expect(found, `mail to ${to}`).toBeDefined();
  }).toPass({ timeout: 10_000 });
  return found as { subject: string; body: string };
}
const used = new Set<string>();
/** The newest code sent to an address that was not used before. */
export async function codeFor(to: string): Promise<string> {
  let code = "";
  await expect(async () => {
    code = /^\d{6}/.exec((await mail(to, /^\d{6}/)).subject)?.[0] ?? "";
    expect(used.has(code + to)).toBe(false);
  }).toPass({ timeout: 10_000 });
  used.add(code + to);
  return code;
}

export type Passkey = { credentialId: string; isResidentCredential: boolean; privateKey: string; signCount: number };
const devices = new WeakMap<Page, Keys>();

/** A device that can make and use passkeys, made of software that Chromium has for tests. */
export class Keys {
  private readonly session: CDPSession;
  private readonly id: string;
  private constructor(session: CDPSession, id: string) {
    this.session = session;
    this.id = id;
  }
  /** Those of this page. It has only one device. */
  static async on(page: Page): Promise<Keys> {
    const before = devices.get(page);
    if (before) return before;
    const session = await page.context().newCDPSession(page);
    await session.send("WebAuthn.enable");
    const options = { protocol: "ctap2", transport: "internal", hasResidentKey: true, hasUserVerification: true, isUserVerified: true, automaticPresenceSimulation: true } as const;
    const { authenticatorId } = await session.send("WebAuthn.addVirtualAuthenticator", { options });
    const keys = new Keys(session, authenticatorId);
    devices.set(page, keys);
    return keys;
  }
  /** The same passkeys on another device, as a password manager keeps them. */
  async copyTo(other: Keys): Promise<void> {
    for (const credential of await this.all()) await other.add(credential);
  }
  /** Every passkey on this device, for `add` on another. */
  async all(): Promise<Passkey[]> {
    return (await this.session.send("WebAuthn.getCredentials", { authenticatorId: this.id })).credentials;
  }
  async add(credential: Passkey): Promise<void> {
    await this.session.send("WebAuthn.addCredential", { authenticatorId: this.id, credential });
  }
  /** The device is lost, with every passkey on it. */
  async lose(): Promise<void> {
    await this.session.send("WebAuthn.clearCredentials", { authenticatorId: this.id });
  }
}

/** Signs up with a passkey, from the first page. Gives the recovery code. */
export async function signUp(page: Page, name: string, email: string): Promise<string> {
  // An invitation begins with the address, because most who get one have no account.
  if (!page.url().includes("/join/")) await page.getByRole("button", { name: /^Create (an|your) account$/ }).click();
  await page.getByLabel("Email address").fill(email);
  await page.getByRole("button", { name: "Send me a code" }).click();
  await page.getByLabel("Code from the email").fill(await codeFor(email));
  await page.getByRole("button", { name: "Continue" }).click();
  await page.getByLabel("Name").fill(name);
  await page.getByRole("button", { name: "Create a passkey" }).click();
  const code = (await page.locator(".copyable code").textContent()) ?? "";
  expect(code).toMatch(/^([A-Z2-7]{5}-){3}[A-Z2-7]{5}$/);
  await page.getByRole("button", { name: "I have kept it" }).click();
  return code;
}

/** The six digits an authenticator app shows for a secret, now or some steps of 30 seconds ahead. */
export function appCode(secret: string, ahead = 0): string {
  const bits = [...secret.replaceAll(/\s/g, "")].map((c) => "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567".indexOf(c).toString(2).padStart(5, "0")).join("");
  const key = Buffer.from((bits.match(/.{8}/g) ?? []).map((b) => Number.parseInt(b, 2)));
  const step = Buffer.alloc(8);
  step.writeBigUInt64BE(BigInt(Math.floor(Date.now() / 30_000) + ahead));
  const mac = createHmac("sha1", key).update(step).digest();
  const at = (mac[19] ?? 0) & 15;
  return String((mac.readUInt32BE(at) & 0x7fffffff) % 1_000_000).padStart(6, "0");
}

/**
 * Someone who is in the organization and signed in, for scripts about something else. Call it
 * before the page is there, so that a film does not wait for it: put `cookies` on the page's
 * context, and the page is theirs.
 */
export async function member(browser: Browser, name: string, email = `${name.toLowerCase().replaceAll(/\W/g, ".")}.${randomBytes(4).toString("hex")}@example.com`): Promise<{ id: string; cookies: Awaited<ReturnType<BrowserContext["cookies"]>> }> {
  const boss = Agent.owner(await request.newContext({ baseURL: process.env.E2E_URL ?? "" }));
  await boss.use("access_invite", { email });
  const link = /http\S+\/join\/\S+/.exec((await mail(email, /invited you/)).body)?.[0] ?? "";
  // Only Chromium has pretend passkeys, so people join there also when the script runs in another browser.
  const other = browser.browserType().name() === "chromium" ? undefined : await chromium.launch({ channel: "chromium" });
  const context = await (other ?? browser).newContext({ baseURL: process.env.E2E_URL ?? "" });
  const page = await context.newPage();
  await Keys.on(page);
  await page.goto(link);
  await signUp(page, name, email);
  await expect(page.getByRole("navigation", { name: "Main screens" }).first()).toBeVisible();
  const { output } = await (await page.request.post(`/api/v1/${org}/access.me`, { data: {} })).json();
  const cookies = await context.cookies();
  await context.close();
  await other?.close();
  return { id: output.id, cookies };
}
