// A stand-in for a model provider. It speaks the chat completions protocol, and what it says is
// written by the script that starts it, so a recording needs no key and always goes the same way.
import { type Server, createServer } from "node:http";
import type { AddressInfo } from "node:net";

type Message = { role: string; content: string };
/** What Plumbline asks of a model that was just connected: to use this one tool, which no agent has. */
const TRIED = "ready";
/** What it asks for in one answer: tools with their input. It thinks aloud first if there is a thought. */
export type Line = { thought?: string; uses: [string, object][]; /** How long this answer takes, if not as long as the others. */ thinks?: number };

export class Mind {
  private readonly server: Server;
  /** What it was asked, for checks. */
  readonly heard: { model: string; messages: Message[] }[] = [];
  /** It refuses the key for as long as this is set. */
  refuses = false;
  /** It is out of order for as long as this is set. */
  away = false;

  /** `next` gives the answer to a conversation, by how many times the model has answered in it. */
  constructor(next: (turn: number, messages: Message[]) => Line, thinks = 0) {
    this.server = createServer((request, response) => {
      const parts: Buffer[] = [];
      request.on("data", (part: Buffer) => parts.push(part));
      request.on("end", () => {
        if (this.refuses || this.away) {
          response.statusCode = this.refuses ? 401 : 503;
          response.setHeader("content-type", "application/json");
          response.end(JSON.stringify({ error: { message: this.refuses ? "This key was revoked." : "Out of order." } }));
          return;
        }
        const asked = JSON.parse(Buffer.concat(parts).toString()) as { model: string; messages: Message[]; tools?: { function: { name: string } }[] };
        const isTried = asked.tools?.length === 1 && asked.tools[0]?.function.name === TRIED;
        if (!isTried) this.heard.push(asked);
        const turn = asked.messages.filter((m) => m.role === "assistant").length;
        const line: Line = isTried ? { uses: [[TRIED, {}]] } : next(turn, asked.messages);
        const tool_calls = line.uses.map(([name, input], n) => ({ id: `${turn}-${n}`, type: "function", function: { name, arguments: JSON.stringify(input) } }));
        const message = { role: "assistant", content: line.thought ?? "", tool_calls };
        const answer = { choices: [{ message, finish_reason: "tool_calls" }], usage: { prompt_tokens: 1800 + turn * 400, completion_tokens: 160 } };
        setTimeout(() => {
          response.setHeader("content-type", "application/json");
          response.end(JSON.stringify(answer));
        }, isTried ? 100 : (line.thinks ?? thinks));
      });
    });
  }

  async start(): Promise<string> {
    // A server in a container finds this machine under another address.
    const host = process.env.MIND_HOST ?? "127.0.0.1";
    await new Promise<void>((ready) => this.server.listen(0, host, ready));
    return `http://${host}:${(this.server.address() as AddressInfo).port}/v1`;
  }
  stop(): void {
    this.server.close();
    this.server.closeAllConnections();
  }
}
