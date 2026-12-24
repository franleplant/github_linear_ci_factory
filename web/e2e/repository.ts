// A repository to work in with the ordinary git program, in a folder of its own.
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { type Agent, org } from "./product";

export class Repository {
  private readonly at = mkdtempSync(join(tmpdir(), "repository-"));
  private constructor(
    readonly id: string,
    name: string,
  ) {
    this.git("init", "-q", "-b", "main");
    const url = new URL(process.env.E2E_URL ?? "");
    url.username = "sam";
    url.password = process.env.E2E_TOKEN ?? "";
    this.git("remote", "add", "origin", `${url}git/${org}/${name}.git`);
  }
  static async create(owner: Agent, name: string): Promise<Repository> {
    return new Repository((await owner.use("code_create", { name })).id, name);
  }
  /** Without the settings of whoever runs it. */
  git(...args: string[]): string {
    const who = { GIT_AUTHOR_NAME: "Sam", GIT_AUTHOR_EMAIL: "sam@example.com", GIT_COMMITTER_NAME: "Sam", GIT_COMMITTER_EMAIL: "sam@example.com" };
    return execFileSync("git", args, { cwd: this.at, encoding: "utf8", env: { ...process.env, ...who, GIT_TERMINAL_PROMPT: "0", GIT_CONFIG_GLOBAL: "/dev/null", GIT_CONFIG_SYSTEM: "/dev/null" }, stdio: "pipe" }).trim();
  }
  /** Commits these files and pushes. Gives back the commit. */
  push(message: string, files: Record<string, string>): string {
    for (const [path, text] of Object.entries(files)) {
      mkdirSync(dirname(join(this.at, path)), { recursive: true });
      writeFileSync(join(this.at, path), text);
    }
    this.git("add", "-A");
    this.git("commit", "-q", "-m", message);
    this.git("push", "-q", "origin", "HEAD");
    return this.git("rev-parse", "HEAD");
  }
}
