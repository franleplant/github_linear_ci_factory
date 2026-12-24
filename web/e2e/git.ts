// The ordinary git program, for scripts that push.
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { org } from "./product";

/** A folder of its own, connected to a repository as someone: the owner, unless a token says otherwise. */
export class Project {
  readonly at = mkdtempSync(join(tmpdir(), "project-"));
  private readonly name: string;
  /** When its commits are made, if not now. */
  when: Date | undefined;
  constructor(repo: string, name = "Sam", token = process.env.E2E_TOKEN ?? "") {
    this.name = name;
    this.git("init", "-q", "-b", "main");
    const url = new URL(process.env.E2E_URL ?? "");
    url.username = name.toLowerCase();
    url.password = token;
    this.git("remote", "add", "origin", `${url}git/${org}/${repo}.git`);
  }
  git(...args: string[]): string {
    const email = `${this.name.toLowerCase()}@example.com`;
    // Whatever this computer has set up for git stays out of it.
    const env = { ...process.env, GIT_CONFIG_GLOBAL: "/dev/null", GIT_CONFIG_SYSTEM: "/dev/null", GIT_AUTHOR_NAME: this.name, GIT_AUTHOR_EMAIL: email, GIT_COMMITTER_NAME: this.name, GIT_COMMITTER_EMAIL: email, GIT_TERMINAL_PROMPT: "0", ...(this.when ? { GIT_AUTHOR_DATE: this.when.toISOString(), GIT_COMMITTER_DATE: this.when.toISOString() } : {}) };
    return execFileSync("git", args, { cwd: this.at, encoding: "utf8", env, stdio: "pipe" }).trim();
  }
  commit(message: string, files: Record<string, string | Buffer>): string {
    for (const [path, text] of Object.entries(files)) {
      mkdirSync(dirname(join(this.at, path)), { recursive: true });
      writeFileSync(join(this.at, path), text);
    }
    this.git("add", "-A");
    this.git("commit", "-q", "-m", message);
    return this.git("rev-parse", "HEAD");
  }
}
