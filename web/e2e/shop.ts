// A repository to show evidence on: real code, and what real tools said about it. See shop/README.md.
import { execFileSync } from "node:child_process";
import { cpSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { APIRequestContext, Page } from "@playwright/test";
import { Agent, inPerson, org } from "./product";

const files = join(import.meta.dirname, "shop");
export type Version = "before" | "first" | "second";

/** What was handed in, in the order that tools finish. */
const outputs: [format: string, files: string[]][] = [
  ["lean", ["lean.txt"]],
  ["kani", ["kani.txt"]],
  ["tlc", ["tlc.txt", "Till.cfg"]],
  ["cargo_test", ["cargo-test.txt"]],
  ["lcov", ["lcov.info"]],
  ["axe", ["axe.json"]],
  ["evidence", ["speed.json"]],
  ["evidence", ["recordings.json", "order.webm", "order.png"]],
];

export class Shop {
  readonly repo: string;
  /** Writes the change. */
  readonly ada: Agent;
  /** Runs the tools, and is the one the repository accepts reports from. */
  readonly runner: Agent;
  private readonly tree: string;
  private readonly remote: string;

  private readonly boss: Agent;

  private constructor(repo: string, name: string, boss: Agent, ada: Agent, runner: Agent) {
    this.boss = boss;
    this.repo = repo;
    this.ada = ada;
    this.runner = runner;
    this.tree = mkdtempSync(join(tmpdir(), "shop-"));
    this.remote = `${process.env.E2E_URL ?? "http://127.0.0.1:8080"}/git/${org}/${name}`;
    this.git("init", "-q", "-b", "main");
  }

  static async open(page: Page, request: APIRequestContext, name = "shop"): Promise<Shop> {
    const boss = Agent.owner(request);
    const repo = (await boss.use("code_create", { name, description: "Takes payments and gives them back" })).id;
    const ada = await Agent.at(request, "Ada", `repo:${repo}`);
    const runner = await Agent.at(request, "Runner", `repo:${repo}`);
    await inPerson(page, "evidence_set_policy", { repo, settings: { trusted: [{ member: runner.id }] }, reason: "It runs our checks elsewhere." });
    return new Shop(repo, name, boss, ada, runner);
  }

  private git(...args: string[]): string {
    return this.as(undefined, ...args);
  }
  private as(pusher: Agent | undefined, ...args: string[]): string {
    const who = ["-c", "user.name=Ada", "-c", "user.email=ada@example.com", "-c", "commit.gpgsign=false"];
    const basic = Buffer.from(`x:${pusher?.token}`).toString("base64");
    const secret = { GIT_CONFIG_COUNT: "1", GIT_CONFIG_KEY_0: "http.extraHeader", GIT_CONFIG_VALUE_0: `Authorization: Basic ${basic}` };
    const env = { ...process.env, ...(pusher ? secret : {}) };
    return execFileSync("git", [...who, ...args], { cwd: this.tree, env, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }).trim();
  }
  /** Commits one version of the shop, with `more` files on top, and pushes it. */
  push(version: Version, branch: string, message: string, more: Record<string, string> = {}): string {
    if (this.git("branch", "--show-current") !== branch) this.git("checkout", "-q", "-b", branch);
    cpSync(join(files, version), this.tree, { recursive: true });
    for (const [path, text] of Object.entries(more)) writeFileSync(join(this.tree, path), text);
    this.git("add", "-A");
    this.git("commit", "-qm", message);
    // Only someone who manages the repository can push what it calls critical.
    this.as(branch === "main" ? this.boss : this.ada, "push", "-q", this.remote, `HEAD:${branch}`);
    return this.git("rev-parse", "HEAD");
  }
  /** Hands in what the tools printed about a version, or only some of it. */
  async submit(version: Version, commit: string, only?: string[]): Promise<void> {
    const dir = join(files, "evidence", version);
    for (const [format, names] of outputs) {
      if (only && !only.includes(names[0] ?? "")) continue;
      const ids: string[] = [];
      for (const name of names) ids.push(await this.runner.upload(name, readFileSync(join(dir, name))));
      await this.runner.use("evidence_submit", { repo: this.repo, commit, format, files: ids, from: "The shop's own machine" });
    }
  }
}

/** A repository whose main branch has a property, and a branch that gives back parts of orders. */
export async function shop(page: Page, request: APIRequestContext, name?: string) {
  const made = await Shop.open(page, request, name);
  const base = made.push("before", "main", "Take payments and give them back");
  await made.submit("before", base);
  const boss = Agent.owner(request);
  const { repo } = made;
  const property = await boss.use("evidence_add_claim", { repo, paths: ["src/**"], text: "An order never gives back more than was paid for it." });
  const link = (claim: string, check: string, reading: string, more: object = {}) => made.ada.use("evidence_link", { repo, claim, check, reading, ...more });
  await link(property.id, "Kani/refund::proofs::never_more_than_was_paid", "For every order and every amount a computer can hold, what went back is at most what was paid.");
  return { shop: made, base, property: property.id as string, link, boss };
}

/** The claims a branch makes, with the checks that are to show them. */
export async function claims({ shop: made, link }: Pick<Awaited<ReturnType<typeof shop>>, "shop" | "link">, on: string) {
  const claim = async (text: string): Promise<string> => (await made.ada.use("evidence_add_claim", { on, text })).id;
  const clerks = await claim("Two clerks giving money back on one order at the same time cannot give back more than was paid.");
  await link(clerks, "TLC/Till.NeverMoreThanPaid", "However the steps of the clerks fall, the total that went back stays at or below what was paid.", {
    model: true,
    // Only the second version has this test. Until then nothing ties the model to the code.
    tied_by: ["cargo test/till::the_till_does_only_what_the_model_can"],
  });
  const often = await claim("However often parts of an order are given back, the total stays at or below what was paid.");
  const tie = "cargo test/refund::the_code_does_what_the_proved_rule_says";
  await link(often, "Lean/never_more_than_paid", "For any order and any list of amounts, giving them back one after the other never exceeds what was paid.", { model: true, tied_by: [tie] });
  const part = await claim("A clerk can give back a part of an order, and the page says how much was kept.");
  await link(part, "film.mjs/A clerk gives money back, after", "The recording shows a clerk giving back 15.00 of 42.00, and the page saying that 27.00 was kept.");
  const receipt = await claim("The receipt says how much went back and how much was kept.");
  await link(receipt, "cargo test/refund::the_receipt_says_how_much_went_back", "For one order of 42.00 with 15.00 given back, the receipt has these three lines.");
  const old = await claim("Orders that were given back whole before this change still say so.");
  return { clerks, often, part, receipt, old };
}
