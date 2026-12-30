// A stand-in for an outside service, such as Sentry, for scripts that connect one.
import { createHmac } from "node:crypto";
import { type Server, createServer } from "node:http";
import type { AddressInfo } from "node:net";

export class Service {
  private readonly server: Server;
  /** The requests it got, for checks. */
  readonly heard: { method: string; url: string; key: string }[] = [];
  /** What it answers to a request with this key, if not 200. */
  status = (_key: string): number => 200;

  constructor(answer: (url: string) => object) {
    this.server = createServer((request, response) => {
      const url = request.url ?? "";
      this.heard.push({ method: request.method ?? "", url, key: request.headers.authorization ?? "" });
      response.setHeader("content-type", "application/json");
      response.statusCode = this.status(request.headers.authorization ?? "");
      response.end(JSON.stringify(response.statusCode === 200 ? answer(url) : {}));
    });
  }
  async start(): Promise<string> {
    await new Promise<void>((ready) => this.server.listen(0, "127.0.0.1", ready));
    return `http://127.0.0.1:${(this.server.address() as AddressInfo).port}`;
  }
  stop(): void {
    this.server.close();
    this.server.closeAllConnections();
  }
}

/** What a service signs its message with. */
export const signed = (secret: string, body: string): string => createHmac("sha256", secret).update(body).digest("hex");
