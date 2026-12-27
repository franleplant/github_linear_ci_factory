// What the journeys have in common: a small shop with its tests and films, the real runner program,
// which works in real containers, and agents of Plumbline whose model is a stand-in.
//
// Only the model is pretended. It says what is written in the journey, one answer after another. All
// that comes of it is real: the operations, the commits, the commands, the tests and the films.
import { type ChildProcess, spawn } from "node:child_process";
import { createHash, randomBytes } from "node:crypto";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join, relative } from "node:path";
import type { APIRequestContext } from "@playwright/test";
import { expect } from "../film";
import { Project } from "../git";
import { type Line, Mind } from "../mind";
import { Agent, asSam, org } from "../product";

export const filming = process.env.RECORD === "1";
export const IMAGE = "mcr.microsoft.com/playwright:v1.65.2-noble";
const at = join(import.meta.dirname, "shop");

/** The files of the shop. */
export function shopFiles(): Record<string, string> {
  const all = readdirSync(at, { recursive: true, withFileTypes: true }).filter((f) => f.isFile());
  return Object.fromEntries(all.map((f) => join(f.parentPath, f.name)).map((f) => [relative(at, f), readFileSync(f, "utf8")]));
}

export type Shop = { boss: Agent; repo: string; name: string; team: string; main: Project };

/** A team with a repository that has the shop in it. */
export async function openShop(request: APIRequestContext, name: string, change: Record<string, string> = {}): Promise<Shop> {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: name[0]?.toUpperCase() + name.slice(1), handle: name });
  const repo = (await boss.use("code_create", { name, description: "Sells tea" })).id as string;
  await boss.use("access_give", { place: `repo:${repo}`, to: { team: name }, level: "write" });
  const main = new Project(name);
  main.commit("Open the tea shop", { ...shopFiles(), ...change });
  main.git("push", "-q", "origin", "main");
  // The workflow may fetch packages, so whoever manages the repository accepts it once.
  let waits: { workflow: string; waits?: { version: number } } | undefined;
  await expect(async () => {
    waits = (await boss.use("workflows_in_code", { repo })).files[0];
    expect(waits?.waits).toBeTruthy();
  }).toPass({ timeout: 10_000 });
  if (waits?.waits) await asSam(request, "workflows_accept", { workflow: waits.workflow, version: waits.waits.version });
  return { boss, repo, name, team: name, main };
}

/** The runner program, attached to one place. */
export class Runner {
  private readonly program: ChildProcess | undefined;
  private said = "";
  private constructor(program?: ChildProcess) {
    this.program = program;
    const hear = (d: Buffer) => {
      this.said += d.toString();
    };
    program?.stdout?.on("data", hear);
    program?.stderr?.on("data", hear);
  }
  static async start(boss: Agent, place: string, atOnce = 3): Promise<Runner> {
    // scripts/try_stranger.py attached one as docs/OPERATE.md says.
    if (process.env.ATTACHED) return new Runner();
    const key = randomBytes(32).toString("hex");
    const { id } = await boss.use("machines_add", { place, name: "Build machine", hash: createHash("sha256").update(key).digest("hex") });
    // Images stay there from one time to the next.
    const args = ["start", "--server", process.env.E2E_URL ?? "", "--org", org, "--machine", id, "--dir", process.env.RUNNER_DIR ?? "/var/tmp/journeys-runner", "--at-once", String(atOnce)];
    const ca = process.env.SSL_CERT_FILE;
    if (ca && existsSync(ca)) args.push("--ca", ca);
    const program = spawn(`${process.env.BUILT}/runner`, args, { env: { ...process.env, RUNNER_KEY: key }, stdio: ["ignore", "pipe", "pipe"] });
    return new Runner(program);
  }
  stop(): void {
    this.program?.kill();
    if (this.said) console.log(`The runner said:\n${this.said.slice(-3000)}`);
  }
}

/** What an agent does next, given what its tools answered last and what it was told at first. */
type Next = (last: string, told: string) => Line | undefined;
/** One answer of an agent. A function that gives nothing is asked again later, once something changed. */
export type Part = Line | Next;
type Heard = { role: string; content: unknown };
const words = (m: Heard | undefined): string => (typeof m?.content === "string" ? m.content : JSON.stringify(m?.content ?? ""));

/** A model that plays several agents. Each part is found by words that only its task or instructions have. */
export class Cast {
  private readonly mind: Mind;
  private provider = "";
  private readonly boss: Agent;
  readonly model: string;
  constructor(boss: Agent, name: string, parts: { when: string; says: Part[] }[], thinks = filming ? 2500 : 50) {
    this.boss = boss;
    this.model = name;
    // Which line was given to each turn of each conversation, so that a request that is repeated gets the same.
    const given = new Map<string, number[]>();
    this.mind = new Mind((turn, messages) => {
      const all = messages.map(words);
      const told = all.slice(0, 2).join("\n");
      const part = parts.find((p) => told.includes(p.when));
      if (!part) throw new Error(`Nobody plays this part: ${told.slice(-600)}`);
      const lines = given.get(told) ?? [];
      given.set(told, lines);
      const at = turn === 0 ? 0 : (lines[turn - 1] ?? 0);
      const next = part.says[Math.min(at, part.says.length - 1)] as Part;
      // Everything since the model last spoke.
      const since = messages.findLastIndex((m) => m.role === "assistant");
      const line = typeof next === "function" ? next(all.slice(since + 1).join("\n"), told) : next;
      lines[turn] = line ? at + 1 : at;
      if (line) return line;
      // Asks the same again, after a moment, and after a longer one each time: asking costs money.
      const asked = lines.filter((l) => l === at).length;
      const before = [...messages].reverse().find((m) => m.role === "assistant") as unknown as { tool_calls: { function: { name: string; arguments: string } }[] };
      const again = before.tool_calls.map((c) => [c.function.name, JSON.parse(c.function.arguments)] as [string, object]).filter(([name]) => name !== "run");
      return { uses: [["run", { command: `sleep ${Math.min(2 * asked, 20)}` }], ...again] };
    }, thinks);
  }
  async start(): Promise<void> {
    const models = [{ name: this.model, context: 200_000, output: 8000, costs: { input: 3, output: 15 } }];
    this.provider = (await this.boss.use("providers_connect", { kind: "compatible", name: `Stand-in for a model, ${this.model}`, address: await this.mind.start(), uses: ["agents", "drafts", "answers", "suggestions", "retellings"], models })).id;
  }
  async stop(): Promise<void> {
    await this.boss.use("providers_disconnect", { provider: this.provider }).catch(() => undefined);
    this.mind.stop();
  }
  get heard() {
    return this.mind.heard;
  }
}

/** Uses an operation. */
export const use = (operation: string, input: object): [string, object] => ["use", { operation, input }];
export const run = (command: string, seconds = 300): [string, object] => ["run", { command, seconds }];
export const plan = (...all: string[]): [string, object] => {
  // What is done is marked with a tick.
  return ["plan", { milestones: all.map((t) => ({ text: t.replace(/^✓ /, ""), done: t.startsWith("✓ ") })) }];
};
/** Someone who can use operations: an agent or program, or a person on screen. */
export type User = Pick<Agent, "use">;
/** What a person does on screen, without the screen, for what a journey only needs to have happened. */
export function onScreen(request: APIRequestContext, person: { cookies: { name: string; value: string }[] }): User {
  const cookie = person.cookies.map((c) => `${c.name}=${c.value}`).join("; ");
  return {
    async use(tool, input) {
      const answer = await request.post(`/api/v1/${org}/${tool.replace("_", ".")}`, { data: input, headers: { cookie } });
      expect(answer.ok(), await answer.text()).toBe(true);
      return (await answer.json()).output;
    },
  };
}
/** A ready-made workflow as the product ships it, changed as a team would, and turned on. */
export async function readyMade(boss: User, id: string, places: object, change: (text: string) => string, flow: (text: string) => string = (text) => text): Promise<{ workflow: string; agent: string }> {
  const made = await boss.use("agents_add_ready_made", { ready_made: id, ...places });
  const agent = made.agents[0].id ?? made.agents[0];
  const old = await boss.use("agents_get", { agent });
  await boss.use("agents_save", { agent, text: change(old.text) });
  const workflow = made.workflow.id ?? made.workflow;
  await boss.use("workflows_save", { workflow, text: flow((await boss.use("workflows_get", { workflow })).version.text) });
  await boss.use("workflows_turn_on", { workflow });
  return { workflow, agent };
}
/** Waits for something that machines and agents need a while for. */
export const eventually = <T>(ask: () => Promise<T>, seconds = 240) => expect.poll(ask, { timeout: seconds * 1000, intervals: [500] });

/**
 * What each agent is told about its machine and model, added to the text of a ready-made one.
 * Journeys share an organization, so where a person calls an agent by name, it needs a name of its own.
 * One that was added for a repository with code may have an image for it already.
 */
export const equipped = (model: string, name?: string) => (text: string) => `${text.replace(/^name = .*$/m, (l) => `${name ? `name = "${name}"` : l}\nmodel = "${model}"`).replace(/\n\[machine\]\nimage = .*\n/, "")}\n[machine]\nimage = "${IMAGE}"\n`;
/**
 * What a team sets up once so that small changes need nobody: Builder turns tickets into pull
 * requests, Reviewer judges them, and the branch, its queue and its policy say what that takes.
 */
export async function unattended(request: APIRequestContext, shop: Shop, model: string, reviews: User, evidence: object[] = [], name?: string): Promise<{ builder: { workflow: string; agent: string }; reviewer: { workflow: string; agent: string } }> {
  const { boss, repo, team } = shop;
  const builder = await readyMade(boss, "ticket-to-pull", { team: `team:${team}`, repo: `repo:${repo}` }, equipped(model, name), (text) => text.replace(/^reach = .*\n/m, "").replace(/^\[may\]$/m, '[may]\nreach = ["registry.npmjs.org"]'));
  return { builder, reviewer: await landing(request, shop, model, reviews, "test", evidence) };
}
/** The second half of that: who judges a change, and what lets it merge with nobody pressing anything. */
export async function landing(request: APIRequestContext, shop: Pick<Shop, "repo" | "team">, model: string, reviews: User, check: string, evidence: object[]): Promise<{ workflow: string; agent: string }> {
  const { repo, team } = shop;
  const places = { team: `team:${team}`, repo: `repo:${repo}` };
  // Someone else answers for the reviewer, so that nobody judges the work of their own agent.
  const judges = (text: string) => text.replace('"evidence.review_claim"', '"evidence.review_claim", "evidence.accept_match", "evidence.accept_warning", "pulls.approve"').replace(/Otherwise leave a remark[^"]*?for people\./s, "Approve it if you found nothing.");
  const reviewer = await readyMade(reviews, "review-pull", places, (text) => judges(equipped(model)(text)));
  const rule = { pattern: "main", push: "nobody", queue: true, checks: [check], approvals: 1, review: { agents: "always", same_sponsor: false } };
  await asSam(request, "code_set_rule", { repo, rule, reason: "Every change is reviewed and tested as it lands." });
  await asSam(request, "queue_set", { repo, most: 5, least: 1, wait_minutes: 0, retries: 1, reason: "Tests are quick, so nobody has to wait." });
  await asSam(request, "pulls_set_unattended", {
    repo,
    policy: { pattern: "main", mode: "on", except: [".forge/**"], files: 5, lines: 60, risk: "medium", evidence },
    reason: "Small changes with a test and a review need nobody to wait for.",
  });
  return reviewer;
}
/** The part of what an agent was told after some words, such as the id of what it works on. */
export const after = (told: string, words: RegExp): string => told.match(words)?.[1] ?? "";
/** What tools answered, with the quotes that JSON inside JSON has taken off. */
export const plain = (answer: string): string => answer.replaceAll("\\", "");
/** The ids of claims in what `evidence.view` answered, in the order asked for. */
export const claimsIn = (answer: string, texts: string[]): string[] => texts.map((c) => new RegExp(`"id":\\s*"([a-z0-9-]+)"[^{}]*?"text":\\s*"${c}`).exec(plain(answer))?.[1] ?? "");
