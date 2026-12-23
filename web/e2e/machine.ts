// A machine that does the steps of workflows, for scripts that show runs. It takes work, writes to
// the log and answers through the same operations as the runner program. What commands really do is
// tested with the runner itself, by scripts/check.sh runner.
import { createHash, randomBytes } from "node:crypto";
import type { APIRequestContext } from "@playwright/test";
import { type Agent, org } from "./product";

type Attempt = { run: string; at: number; item: number; attempt: number };

export class Machine {
  private parts = 0;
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

  /** Waits for a step to do, and takes it. */
  async take(): Promise<Attempt> {
    for (let tries = 0; tries < 50; tries++) {
      const { work } = await this.owner.use("machines_take", { ...this.me, doing: [] });
      if (work) {
        this.parts = 0;
        return work.attempt as Attempt;
      }
      await new Promise((r) => setTimeout(r, 100));
    }
    throw new Error("There was no work to take.");
  }
  async say(attempt: Attempt, text: string): Promise<void> {
    await this.owner.use("machines_say", { ...this.me, attempt, part: this.parts++, text });
  }
  async finish(attempt: Attempt, ok: boolean, more: { note?: string; output?: unknown; by_command?: boolean } = {}): Promise<void> {
    await this.owner.use("machines_finish", { ...this.me, attempt, ok, ...more });
  }
  /** Leaves a file behind, as the step's first `keep` asks or another. */
  async keep(attempt: Attempt, name: string, contents: string | Buffer, which = 0): Promise<void> {
    const params = { ...attempt, name, keep: which };
    const answer = await this.request.post(`/machines/${org}/files`, { headers: { authorization: `Machine ${this.machine}:${this.key}` }, params, data: contents });
    if (!answer.ok()) throw new Error(await answer.text());
  }
}
