// Real code and a real machine for recordings: commits are pushed with git, and the checks of a
// workflow run as commands on exactly the commit that they are about. It takes work the way the
// runner program does, one step at a time when the script says so, so that a film can follow.
import { execFileSync } from "node:child_process";
import { createHash, randomBytes } from "node:crypto";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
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

  private commit(files: Files, message: string): void {
    for (const [name, text] of Object.entries(files)) {
      mkdirSync(dirname(join(this.at, name)), { recursive: true });
      writeFileSync(join(this.at, name), text);
    }
    git(this.at, "add", "-A");
    git(this.at, "commit", "-q", "-m", message);
  }
  /** Pushes a commit to a branch, which starts from `from` if it is new. */
  push(branch: string, files: Files, message: string, from = "origin/main"): string {
    const known = git(this.at, "branch", "--list", branch) !== "";
    git(this.at, "checkout", "-q", ...(known ? [branch] : ["-b", branch, from]));
    this.commit(files, message);
    git(this.at, "push", "-q", "origin", branch);
    return git(this.at, "rev-parse", "HEAD");
  }
  /** Runs a command on a commit, as a machine would, and says whether it passed. */
  run(commit: string, command: string): { ok: boolean; said: string } {
    const at = mkdtempSync(join(tmpdir(), "run-"));
    try {
      git(this.at, "fetch", "-q", "origin", commit);
      git(this.at, "worktree", "add", "-q", "--detach", join(at, "code"), commit);
      const said = execFileSync("sh", ["-c", command], { cwd: join(at, "code"), encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
      return { ok: true, said };
    } catch (e) {
      const { stdout = "", stderr = "", status } = e as { stdout?: string; stderr?: string; status?: number };
      if (typeof status !== "number") throw e;
      return { ok: false, said: stdout + stderr };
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
      const { ok, said } = options.fails ? { ok: false, said: "The network went away." } : this.code.run(work.contents.commit, work.command);
      const note = ok ? "" : said.trim().slice(-200);
      await this.boss.use("machines_finish", { ...this.me, attempt: work.attempt, ok, note, by_command: true });
      return ok;
    }
    throw new Error("No work came for the machine in six seconds.");
  }
}
