// Real code and a real machine for recordings: commits are pushed with git, and the checks of a
// workflow run as commands on exactly the commit that they are about. It takes work the way the
// runner program does, one step at a time when the script says so, so that a film can follow.
import { execFileSync } from "node:child_process";
import { createHash, randomBytes } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { type Agent, org } from "./product";

const base = process.env.E2E_URL ?? "http://127.0.0.1:8080";
const token = process.env.E2E_TOKEN ?? "";
const sha256 = (text: string): string => createHash("sha256").update(text).digest("hex");

/** Git, without the settings of whoever runs it. */
function git(at: string, ...args: string[]): string {
  const env = {
    PATH: process.env.PATH,
    HOME: at,
    GIT_CONFIG_NOSYSTEM: "1",
    GIT_TERMINAL_PROMPT: "0",
    GIT_AUTHOR_NAME: "Sam",
    GIT_AUTHOR_EMAIL: "sam@example.com",
    GIT_COMMITTER_NAME: "Sam",
    GIT_COMMITTER_EMAIL: "sam@example.com",
  };
  return execFileSync("git", args, { cwd: at, env, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }).trim();
}

export type Files = Record<string, string>;

/** A repository with a working copy. */
export class Code {
  readonly id: string;
  private readonly at: string;
  private constructor(id: string, at: string) {
    this.id = id;
    this.at = at;
  }

  static async create(boss: Agent, name: string, files: Files): Promise<Code> {
    const { id } = await boss.use("code_create", { name });
    const at = mkdtempSync(join(tmpdir(), "copy-"));
    const code = new Code(id, at);
    git(at, "init", "-q", "-b", "main");
    git(at, "remote", "add", "origin", base.replace("://", `://me:${token}@`) + `/git/${org}/${name}`);
    code.commit(files, "Begin");
    git(at, "push", "-q", "origin", "main");
    return code;
  }

  private address(secret: string): string {
    return git(this.at, "remote", "get-url", "origin").replace(`:${token}@`, `:${secret}@`);
  }
  private commit(files: Files, message: string, email = "sam@example.com"): void {
    for (const [name, text] of Object.entries(files)) {
      mkdirSync(dirname(join(this.at, name)), { recursive: true });
      writeFileSync(join(this.at, name), text);
    }
    git(this.at, "add", "-A");
    git(this.at, "commit", "-q", "--author", `${email.split("@")[0]} <${email}>`, "-m", message);
  }
  /** Pushes a commit to a branch, which starts from `from` if it is new. `by` is who wrote it, or else the owner. */
  push(branch: string, files: Files, message: string, from = "origin/main", by?: { token: string; email: string }): string {
    const known = git(this.at, "branch", "--list", branch) !== "";
    git(this.at, "checkout", "-q", ...(known ? [branch] : ["-b", branch, from]));
    this.commit(files, message, by?.email);
    git(this.at, "push", "-q", by ? this.address(by.token) : "origin", branch);
    return git(this.at, "rev-parse", "HEAD");
  }
  /** Learns of what others brought in since. */
  fetch(): void {
    git(this.at, "fetch", "-q", "origin");
  }
  /**
   * Runs a command on a commit, as a machine would, and says whether it passed. `cases` are lines
   * for the file CASES, as the runner writes it, and `keep` are files wanted afterwards.
   */
  run(commit: string | undefined, command: string, cases = "", keep: string[] = []): { ok: boolean; said: string; kept: Files } {
    const at = mkdtempSync(join(tmpdir(), "run-"));
    const kept = (): Files => Object.fromEntries(keep.filter((k) => existsSync(join(at, "code", k))).map((k) => [k, readFileSync(join(at, "code", k), "utf8")]));
    try {
      writeFileSync(join(at, "cases"), cases);
      // What a workflow runs without a commit starts in an empty folder.
      if (commit) {
        git(this.at, "fetch", "-q", "origin", commit);
        git(this.at, "worktree", "add", "-q", "--detach", join(at, "code"), commit);
      } else mkdirSync(join(at, "code"));
      const said = execFileSync("sh", ["-c", command], { cwd: join(at, "code"), env: { ...process.env, CASES: join(at, "cases") }, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
      return { ok: true, said, kept: kept() };
    } catch (e) {
      const { stdout = "", stderr = "", status } = e as { stdout?: string; stderr?: string; status?: number };
      if (typeof status !== "number") throw e;
      return { ok: false, said: stdout + stderr, kept: kept() };
    } finally {
      rmSync(at, { recursive: true, force: true });
      git(this.at, "worktree", "prune");
    }
  }
  /** A file as it is on a branch of the server now. */
  read(branch: string, file: string): string {
    git(this.at, "fetch", "-q", "origin", branch);
    return git(this.at, "show", `FETCH_HEAD:${file}`);
  }
  remove(): void {
    rmSync(this.at, { recursive: true, force: true });
  }
}

/** Runs the commands of workflows, when told to. */
export class Machine {
  private readonly boss: Agent;
  private readonly code: Code;
  private readonly me: { machine: string; key: string };
  private constructor(boss: Agent, code: Code, me: { machine: string; key: string }) {
    this.boss = boss;
    this.code = code;
    this.me = me;
  }
  static async attach(boss: Agent, code: Code): Promise<Machine> {
    const key = randomBytes(32).toString("hex");
    const place = `repo:${code.id}`;
    const made = await boss.use("machines_add", { place, name: "Build machine", hash: sha256(key) });
    return new Machine(boss, code, { machine: made.id, key });
  }
  /** Gives the server a file that a step keeps. */
  private async send(attempt: Record<string, string | number>, keep: number, name: string, text: string): Promise<void> {
    const which = new URLSearchParams({ keep: String(keep), name });
    for (const k of ["run", "at", "item", "attempt"]) which.set(k, String(attempt[k]));
    const headers = { Authorization: `Machine ${this.me.machine}:${this.me.key}` };
    const sent = await fetch(`${base}/machines/${org}/files?${which}`, { method: "POST", headers, body: text });
    if (!sent.ok) throw new Error(await sent.text());
  }
  /** Does all the work there is until none waits. The first may still be on its way, a moment after a push. */
  async workOff(): Promise<void> {
    await this.work();
    await this.workUntil(async () => !(await this.boss.use("machines_waiting", this.me)).work);
  }
  /** Does all the work there is until something is so. `after` runs after each step. */
  async workUntil(done: () => Promise<boolean>, after: () => Promise<void> = async () => undefined): Promise<void> {
    for (let n = 0; n < 150; n++) {
      if (await done()) return;
      if ((await this.boss.use("machines_waiting", this.me)).work) {
        await this.work();
        await after();
      } else await new Promise((r) => setTimeout(r, 100));
    }
    throw new Error("The machine did all the work there was, and it is still not so.");
  }
  /** Takes the next step, waiting for one, and runs its command. `fails` pretends that a check is unreliable. */
  async work(options: { fails?: boolean } = {}): Promise<boolean> {
    for (let n = 0; n < 60; n++) {
      const { work } = await this.boss.use("machines_take", this.me);
      if (!work) {
        await new Promise((r) => setTimeout(r, 100));
        continue;
      }
      const keep = (work.keep ?? []).map((k: { path: string }) => k.path);
      const cases = (work.cases ?? []).map((c: { test: string; seed?: string }) => `${c.test}\t${c.seed ?? ""}\n`).join("");
      const { ok, said, kept } = options.fails ? { ok: false, said: "The network went away.", kept: {} } : this.code.run(work.contents?.commit, work.command, cases, keep);
      for (const [name, text] of Object.entries(kept)) await this.send(work.attempt, keep.indexOf(name), name, text);
      // What it printed is the log of the step, all in one part.
      if (said) await this.boss.use("machines_say", { ...this.me, attempt: work.attempt, part: 0, text: said.slice(-500_000) });
      const note = ok ? "" : said.trim().slice(-200);
      await this.boss.use("machines_finish", { ...this.me, attempt: work.attempt, ok, note, by_command: true });
      return ok;
    }
    throw new Error("No work came for the machine in six seconds.");
  }
}
