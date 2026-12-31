// A machine that does the steps of workflows, for scripts that show runs. It takes work, writes to
// the log and answers through the same operations as the runner program. What commands really do is
// tested with the runner itself, by scripts/check.sh runner.
import { createHash, randomBytes } from "node:crypto";
import { type Socket, connect } from "node:net";
import type { APIRequestContext } from "@playwright/test";
import { type Agent, org } from "./product";

type Attempt = { run: string; at: number; item: number; attempt: number };

export class Machine {
  private readonly parts = new Map<Attempt, number>();
  private constructor(
    private readonly request: APIRequestContext,
    private readonly owner: Agent,
    private readonly machine: string,
    private readonly key: string,
  ) {}

  static async attach(request: APIRequestContext, owner: Agent, name: string, place = "org", group = ""): Promise<Machine> {
    const key = randomBytes(32).toString("hex");
    const { id } = await owner.use("machines_add", { name, place, group, hash: createHash("sha256").update(key).digest("hex") });
    return new Machine(request, owner, id, key);
  }
  private get me() {
    return { machine: this.machine, key: this.key };
  }

  /** Says what kind of machine it is, as the runner program does when it starts. A bare one has no containers. */
  async is(system: string, processor: string, processors: number, gigabytes: number, bare = false): Promise<void> {
    await this.owner.use("machines_report", { ...this.me, is: { system, processor, processors, memory: gigabytes * 1024, bare } });
  }

  /** Waits for a step to do besides those it is `doing`, and takes it. */
  async take(...doing: Attempt[]): Promise<Attempt> {
    for (let tries = 0; tries < 50; tries++) {
      const { work } = await this.owner.use("machines_take", { ...this.me, doing, stills: true });
      if (work) return work.attempt as Attempt;
      await new Promise((r) => setTimeout(r, 100));
    }
    throw new Error("There was no work to take.");
  }
  async say(attempt: Attempt, text: string): Promise<void> {
    const part = this.parts.get(attempt) ?? 0;
    this.parts.set(attempt, part + 1);
    await this.owner.use("machines_say", { ...this.me, attempt, part, text });
  }
  /** Waits until the agent that works here wants something of its machine. */
  async errand(attempt: Attempt): Promise<{ number: number; what: { run?: { command: string }; browse?: { steps: { do: string; on: string }[] } } }> {
    for (let tries = 0; tries < 200; tries++) {
      const { errand } = await this.owner.use("machines_errand", { ...this.me, attempt });
      if (errand) return errand;
      await new Promise((r) => setTimeout(r, 100));
    }
    throw new Error("The agent wanted nothing.");
  }
  /** Whether nothing may move on it, because its run is paused. */
  async still(attempt: Attempt): Promise<boolean> {
    return (await this.owner.use("machines_errand", { ...this.me, attempt })).still;
  }
  async did(attempt: Attempt, number: number, text: string, picture?: { media: string; data: string }, failed = false): Promise<void> {
    await this.owner.use("machines_errand_done", { ...this.me, attempt, number, text, failed, ...(picture && { picture }) });
  }
  /** Asks the model something, as an agent's own program does through its machine, and gives its number. */
  async think(attempt: Attempt, messages: object[]): Promise<number> {
    const body = { model: "its-own-idea", max_tokens: 1000, messages, tools: [{ type: "function", function: { name: "Bash", parameters: {} } }] };
    return (await this.owner.use("machines_think", { ...this.me, attempt, body })).number;
  }
  /** What the model said to that, or nothing as long as it waits. */
  async thought(attempt: Attempt, number: number): Promise<{ content: string } | undefined> {
    const { answer, failed } = await this.owner.use("machines_thought", { ...this.me, attempt, number });
    if (failed) throw new Error(failed.why);
    return answer?.choices[0].message;
  }
  /** The proofs of who the step is, by the variable that says where each is. */
  async proofs(attempt: Attempt): Promise<Record<string, string>> {
    return (await this.owner.use("machines_secrets", { ...this.me, attempt })).proofs;
  }
  async finish(attempt: Attempt, ok: boolean, more: { note?: string; output?: unknown; by_command?: boolean; images?: { name: string; digest: string }[] } = {}): Promise<void> {
    await this.owner.use("machines_finish", { ...this.me, attempt, ok, ...more });
  }
  /** Leaves a file behind, as the step's first `keep` asks or another. */
  async keep(attempt: Attempt, name: string, contents: string | Buffer, which = 0): Promise<void> {
    const params = { ...attempt, name, keep: which };
    const answer = await this.request.post(`/machines/${org}/files`, { headers: { authorization: `Machine ${this.machine}:${this.key}` }, params, data: contents });
    if (!answer.ok()) throw new Error(await answer.text());
  }

  /** Says that it still works, and gives whether a workbench has to stop. */
  async renew(attempt: Attempt, used = false): Promise<boolean> {
    return (await this.owner.use("machines_renew", { ...this.me, attempt, used })).close;
  }
  /** Sends what a workbench has that is not pushed. */
  async unpushed(attempt: Attempt, contents: string): Promise<void> {
    const answer = await this.request.post(`/machines/${org}/files`, { headers: { authorization: `Machine ${this.machine}:${this.key}` }, params: { ...attempt, unpushed: 1 }, data: contents });
    if (!answer.ok()) throw new Error(await answer.text());
  }

  /** Holds a line for each visitor who may come, and says that they can. */
  private async open(attempt: Attempt, meet: (line: WebSocket) => (data: string | ArrayBuffer) => void): Promise<void> {
    const params = new URLSearchParams(Object.entries(attempt).map(([k, v]) => [k, String(v)]));
    const url = `${process.env.E2E_URL?.replace(/^http/, "ws")}/machines/${org}/line?${params}`;
    // Node's own, which can send headers, unlike a browser's.
    const Line = WebSocket as unknown as new (url: string, more: { headers: Record<string, string> }) => WebSocket;
    const hold = () => {
      const line = new Line(url, { headers: { authorization: `Machine ${this.machine}:${this.key}` } });
      line.binaryType = "arraybuffer";
      let visited: ((data: string | ArrayBuffer) => void) | undefined;
      line.onmessage = (m) => {
        if (visited) return visited(m.data);
        visited = meet(line);
        hold();
      };
    };
    for (let i = 0; i < 6; i++) hold();
    await this.owner.use("machines_ready", { ...this.me, attempt });
  }
  /** Lets visitors reach a program at a port of this computer. */
  async serve(attempt: Attempt, port: number): Promise<void> {
    await this.open(attempt, (line) => {
      const program: Socket = connect(port, "127.0.0.1");
      program.on("data", (d) => line.send(d));
      program.on("end", () => line.send("end"));
      program.on("error", () => line.close());
      return (d) => (typeof d === "string" ? program.end() : program.write(Buffer.from(d)));
    });
  }
  /** Shows `banner` at a terminal, and what `answer` gives for each command that is typed. */
  async terminal(attempt: Attempt, banner: string, answer: (command: string) => string): Promise<void> {
    await this.open(attempt, (line) => {
      line.send(Buffer.from(banner));
      let typed = "";
      return (d) => {
        if (typeof d === "string") return;
        for (const c of Buffer.from(d).toString()) {
          if (c === "\r") {
            line.send(Buffer.from(`\r\n${answer(typed)}`));
            typed = "";
          } else {
            typed += c;
            line.send(Buffer.from(c));
          }
        }
      };
    });
  }
}
