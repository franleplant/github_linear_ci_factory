// An organization's identity provider, as Okta or Entra would be: OpenID Connect, for one person at
// a time. It has a page of its own where they sign in, so that a recording shows both sites.
import { type KeyObject, createHash, generateKeyPairSync, randomBytes, sign } from "node:crypto";
import { type Server, createServer } from "node:http";
import type { AddressInfo } from "node:net";

const text = (bytes: Buffer | string): string => Buffer.from(bytes).toString("base64url");

export class Provider {
  readonly secret = randomBytes(16).toString("hex");
  address = "";
  /** Who is at the keyboard. */
  person = { sub: "", name: "", email: "" };
  private readonly key: KeyObject;
  private readonly jwk: object;
  private readonly server: Server;
  private readonly asked = new Map<string, URLSearchParams>();

  private constructor() {
    const pair = generateKeyPairSync("ec", { namedCurve: "P-256" });
    this.key = pair.privateKey;
    this.jwk = pair.publicKey.export({ format: "jwk" });
    this.server = createServer((request, response) => {
      const url = new URL(request.url ?? "/", this.address);
      let body = "";
      request.on("data", (part: Buffer) => (body += part.toString()));
      request.on("end", () => {
        const { status, type, answer } = this.answer(url, new URLSearchParams(body));
        response.writeHead(status, { "content-type": type }).end(answer);
      });
    });
  }
  static async start(): Promise<Provider> {
    const p = new Provider();
    await new Promise<void>((done) => p.server.listen(0, "127.0.0.1", done));
    p.address = `http://localhost:${(p.server.address() as AddressInfo).port}`;
    return p;
  }
  stop(): void {
    this.server.close();
  }

  private answer(url: URL, form: URLSearchParams): { status: number; type: string; answer: string } {
    const json = (value: object, status = 200) => ({ status, type: "application/json", answer: JSON.stringify(value) });
    const at = (path: string) => this.address + path;
    if (url.pathname === "/.well-known/openid-configuration")
      return json({ issuer: this.address, authorization_endpoint: at("/sign-in"), token_endpoint: at("/token"), jwks_uri: at("/keys"), token_endpoint_auth_methods_supported: ["client_secret_basic"] });
    if (url.pathname === "/keys") return json({ keys: [{ ...this.jwk, alg: "ES256", use: "sig" }] });
    if (url.pathname === "/sign-in") {
      const code = randomBytes(12).toString("hex");
      this.asked.set(code, url.searchParams);
      const back = `${url.searchParams.get("redirect_uri")}?code=${code}&state=${encodeURIComponent(url.searchParams.get("state") ?? "")}`;
      return {
        status: 200,
        type: "text/html",
        answer: `<!doctype html><html lang="en"><title>Company sign-in</title><meta name="viewport" content="width=device-width">
          <style>body{font:18px system-ui;background:#123;color:#fff;display:grid;place-items:center;min-height:90vh}main{text-align:center}a{display:inline-block;margin-top:20px;padding:12px 24px;background:#fff;color:#123;border-radius:6px}</style>
          <main><h1>Company sign-in</h1><p>${this.person.name}, ${this.person.email}</p><a href="${back.replaceAll("&", "&amp;")}">Continue as ${this.person.name}</a></main></html>`,
      };
    }
    if (url.pathname === "/token") {
      const asked = this.asked.get(form.get("code") ?? "");
      this.asked.delete(form.get("code") ?? "");
      const proof = createHash("sha256").update(form.get("code_verifier") ?? "").digest("base64url");
      if (!asked || proof !== asked.get("code_challenge")) return json({ error: "invalid_grant" }, 400);
      const now = Math.floor(Date.now() / 1000);
      const claims = { iss: this.address, aud: asked.get("client_id"), exp: now + 60, iat: now, auth_time: now, nonce: asked.get("nonce"), email_verified: true, ...this.person };
      const signed = `${text(JSON.stringify({ alg: "ES256" }))}.${text(JSON.stringify(claims))}`;
      return json({ id_token: `${signed}.${text(sign("sha256", Buffer.from(signed), { key: this.key, dsaEncoding: "ieee-p1363" }))}` });
    }
    return json({}, 404);
  }
}
