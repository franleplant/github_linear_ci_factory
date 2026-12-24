// What a team moves away from: a GitHub on a company's own servers and an export of Slack, both made up.
//
// The repository in it is a real one, served by Git's own program. Around it are issues, reviews and
// releases in the form GitHub gives them. Whatever nobody planned for is refused, so that a new
// question of the product is noticed here.
import { spawn } from "node:child_process";
import { mkdtempSync, readFileSync } from "node:fs";
import type { IncomingMessage, ServerResponse } from "node:http";
import { createServer } from "node:https";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Project } from "../git";
import { shopFiles } from "./workshop";

export const KEY = "a-key-that-may-read-the-harbour-shop";
export const REPO = "harbour/harbour-teas";
const none = { nodes: [], pageInfo: { hasNextPage: false, endCursor: null } };
const all = (nodes: unknown[]) => ({ nodes, pageInfo: { hasNextPage: false, endCursor: null } });
const day = (n: number) => `2026-02-${String(n).padStart(2, "0")}T09:00:00Z`;

const PIPELINE = `name: Test
on: [push, pull_request]
jobs:
  test:
    runs-on: ubuntu-latest
    container: mcr.microsoft.com/playwright:v1.65.2-noble
    steps:
      - uses: actions/checkout@v4
      - run: node --test
  phone:
    runs-on: macos-latest
    steps:
      - uses: actions/checkout@v4
      - run: ./build-the-phone-app.sh
`;

/** Who works there. Bram's address is not public there, so nobody can tell who he is here. */
const PEOPLE: Record<string, { name: string; email: string | null }> = {
  ada: { name: "Ada Lund", email: "ada@harbour.example" },
  bram: { name: "Bram", email: null },
  noor: { name: "Noor Vis", email: "noor@elsewhere.example" },
};
const who = (login: string) => ({ __typename: "User", login, name: PEOPLE[login]?.name });

/** The commits, and where three pull requests stand. The service keeps those by number and not as branches. */
function commits(folder: string) {
  const p = new Project("harbour-teas-elsewhere", "Ada");
  const files = Object.fromEntries(Object.entries(shopFiles()).filter(([path]) => !path.startsWith(".forge/")));
  const first = p.commit("Open the harbour shop", { ...files, ".github/workflows/test.yml": PIPELINE });
  p.git("tag", "v1.0");
  p.git("checkout", "-q", "-b", "count");
  const cart = files["src/cart.js"] ?? "";
  const counted = p.commit("Count every tea in the sum", { "src/cart.js": cart.replace("sum + line.price, 0", "sum + line.price * line.count, 0") });
  p.git("checkout", "-q", "main");
  p.git("merge", "-q", "--no-ff", "-m", "Merge pull request #3 from harbour/count", "count");
  const merge = p.git("rev-parse", "HEAD");
  p.git("checkout", "-q", "-b", "welcome");
  const welcome = p.commit("Say welcome in the readme", { "README.md": `${files["README.md"] ?? ""}\nWelcome to the harbour.\n` });
  p.git("checkout", "-q", "main");
  const bare = join(folder, "harbour", "harbour-teas.git");
  p.git("clone", "-q", "--bare", ".", bare);
  p.git("--git-dir", bare, "update-ref", "refs/pull/3/head", counted);
  p.git("--git-dir", bare, "update-ref", "refs/pull/4/head", welcome);
  p.git("--git-dir", bare, "branch", "-qD", "count");
  return { first, counted, merge, welcome };
}

/** A service that answers as GitHub does, about one repository in its folder. */
export abstract class Service {
  readonly folder = mkdtempSync(join(tmpdir(), "elsewhere-"));
  protected readonly repo: string;
  private readonly people: Record<string, { name: string; email: string | null }>;
  private readonly server = createServer({ cert: readFileSync(process.env.ELSEWHERE_CERT ?? ""), key: readFileSync(process.env.ELSEWHERE_KEY ?? "") }, (q, r) => this.answer(q, r));
  protected address = "";
  /** What it was asked and did not expect. */
  readonly surprised: string[] = [];
  constructor(repo: string, people: Record<string, { name: string; email: string | null }>) {
    this.repo = repo;
    this.people = people;
  }
  protected abstract repository(query: string, page: { n: number; after: string | null }): unknown;
  protected abstract releases(): unknown[];

  async start(): Promise<string> {
    await new Promise<void>((go) => this.server.listen(0, "127.0.0.1", go));
    const at = this.server.address();
    this.address = `https://localhost:${typeof at === "object" && at ? at.port : 0}`;
    return this.address;
  }
  stop(): void {
    this.server.closeAllConnections();
    this.server.close();
  }

  private answer(q: IncomingMessage, r: ServerResponse): void {
    const url = new URL(q.url ?? "/", this.address);
    if (url.pathname.startsWith(`/${this.repo}.git/`)) return this.git(q, r, url);
    let body = "";
    q.on("data", (d: Buffer) => {
      body += d.toString();
    });
    q.on("end", () => {
      const say = (status: number, value: unknown) => r.writeHead(status, { "content-type": "application/json" }).end(JSON.stringify(value));
      if (q.headers.authorization !== `Bearer ${KEY}`) return say(401, { message: "Bad credentials" });
      const login = /^\/api\/v3\/users\/(\w+)$/.exec(url.pathname)?.[1];
      if (login) return say(200, { login, ...this.people[login] });
      if (url.pathname === `/api/v3/repos/${this.repo}/releases`) return say(200, url.searchParams.get("page") === "1" ? this.releases() : []);
      if (url.pathname === `/api/v3/repos/${this.repo}/releases/assets/7`) return r.writeHead(200).end("price list, spring");
      const { query, variables } = (url.pathname === "/api/graphql" ? JSON.parse(body) : { query: "" }) as { query: string; variables: { n: number; after: string | null } };
      const found = query && this.repository(query, variables);
      if (found) return say(200, { data: { repository: found } });
      this.surprised.push(`${url.pathname} ${query}`);
      return say(404, { message: "Not Found" });
    });
  }

  /** Git's own server. The key is the password, as at GitHub. */
  private git(q: IncomingMessage, r: ServerResponse, url: URL): void {
    if (q.headers.authorization !== `Basic ${Buffer.from(`x-access-token:${KEY}`).toString("base64")}`) {
      r.writeHead(401).end();
      return;
    }
    const env = { ...process.env, GIT_PROJECT_ROOT: this.folder, GIT_HTTP_EXPORT_ALL: "1", PATH_INFO: url.pathname, QUERY_STRING: url.search.slice(1), REQUEST_METHOD: q.method, CONTENT_TYPE: q.headers["content-type"] ?? "", HTTP_CONTENT_ENCODING: String(q.headers["content-encoding"] ?? ""), GIT_PROTOCOL: String(q.headers["git-protocol"] ?? "") };
    const program = spawn("git", ["http-backend"], { env });
    q.pipe(program.stdin);
    const out: Buffer[] = [];
    program.stdout.on("data", (d: Buffer) => out.push(d));
    program.on("close", () => {
      const said = Buffer.concat(out);
      const end = said.indexOf("\r\n\r\n");
      const headers = said.subarray(0, end).toString().split("\r\n").map((l) => l.split(": ") as [string, string]);
      const status = Number(headers.find(([k]) => k === "Status")?.[1]?.slice(0, 3) ?? 200);
      r.writeHead(status, Object.fromEntries(headers.filter(([k]) => k !== "Status"))).end(said.subarray(end + 4));
    });
  }
}

export class Elsewhere extends Service {
  private readonly made = commits(this.folder);
  constructor() {
    super(REPO, PEOPLE);
  }
  protected releases() {
    const file = { url: `${this.address}/api/v3/repos/${REPO}/releases/assets/7`, name: "prices.txt", size: 18 };
    const one = { body: "The shop opens. See #1.", draft: false, prerelease: false, author: { login: "ada" } };
    return [
      { ...one, id: 1, tag_name: "v1.0", name: "Opening day", html_url: `${this.address}/${REPO}/releases/tag/v1.0`, created_at: day(6), published_at: day(6), assets: [file] },
      // Someone deleted its tag later.
      { ...one, id: 2, tag_name: "v0.9", name: "Rehearsal", html_url: `${this.address}/${REPO}/releases/tag/v0.9`, created_at: day(3), published_at: day(3), assets: [] },
    ];
  }

  protected repository(q: string): unknown {
    const of = (n: number) => ({ number: n, repository: { nameWithOwner: REPO } });
    const said = (id: string, by: string, body: string, on: number) => ({ id, body, url: `${this.address}/${REPO}/${id}`, createdAt: day(on), author: who(by) });
    if (q.includes("hasWikiEnabled"))
      return { id: "R1", name: "harbour-teas", description: "Sells tea at the harbour", url: `${this.address}/${REPO}`, createdAt: day(1), isPrivate: false, isArchived: false, isEmpty: false, hasWikiEnabled: true, discussions: { totalCount: 2 }, author: who("ada") };
    if (q.includes("milestones(first"))
      return { milestones: all([{ number: 1, title: "Spring opening", description: "Sell tea before the boats come.", url: `${this.address}/${REPO}/milestone/1`, createdAt: day(1), dueOn: "2026-04-01T07:00:00Z", state: "OPEN", author: who("ada") }]) };
    if (q.includes("pullRequests(first")) {
      const pull = (n: number, title: string, more: object) => ({
        number: n, title, body: "", url: `${this.address}/${REPO}/pull/${n}`, createdAt: day(8), closedAt: null, mergedAt: null, state: "OPEN", isDraft: false, isCrossRepository: false, author: who("ada"), mergedBy: null, mergeCommit: null,
        baseRefName: "main", headRepositoryOwner: { login: "harbour" }, reviewRequests: { nodes: [] }, closingIssuesReferences: { nodes: [] }, comments: none, reviews: none, reviewThreads: none, ...more,
      });
      const approval = (id: string, commit: string, body: string) => ({ id, body, url: "", state: "APPROVED", createdAt: day(9), submittedAt: day(9), commit: { oid: commit }, author: who("bram") });
      const thread = {
        isResolved: true, path: "src/cart.js", diffSide: "RIGHT", line: null, startLine: null, originalLine: 2, originalStartLine: null,
        comments: all([{ ...said("t1", "bram", "Does this also hold for three of them?", 9), originalCommit: { oid: this.made.counted } }, { ...said("t2", "ada", "Yes, I tried it with five.", 9), originalCommit: { oid: this.made.counted } }]),
      };
      return {
        pullRequests: all([
          pull(3, "Count every tea in the sum", { body: "Closes #1", state: "MERGED", mergedAt: day(10), closedAt: day(10), mergedBy: who("bram"), mergeCommit: { oid: this.made.merge }, headRefName: "count", headRefOid: this.made.counted, closingIssuesReferences: { nodes: [of(1)] }, comments: all([said("c3", "noor", "Thank you, I paid for one and got two.", 11)]), reviews: all([approval("r1", this.made.counted, "Counts right now.")]), reviewThreads: all([thread]) }),
          pull(4, "Say welcome in the readme", { headRefName: "welcome", headRefOid: this.made.welcome, reviews: all([approval("r2", this.made.welcome, "Friendly.")]) }),
        ]),
      };
    }
    if (q.includes("issues(first")) {
      const issue = (n: number, title: string, more: object) => ({
        number: n, title, body: "", url: `${this.address}/${REPO}/issues/${n}`, createdAt: day(5), closedAt: null, state: "OPEN", stateReason: null, author: who("ada"), assignees: { nodes: [] }, labels: { nodes: [] }, milestone: null, issueType: null, parent: null, duplicateOf: null, blockedBy: { nodes: [] }, comments: none, ...more,
      });
      return {
        issues: all([
          issue(1, "Two of the same tea cost as much as one", { author: who("noor"), body: "I took two green teas and paid for one. Repaired by #3.", state: "CLOSED", stateReason: "COMPLETED", closedAt: day(10), milestone: { number: 1 }, assignees: { nodes: [who("ada")] }, labels: { nodes: [{ name: "money" }] }, comments: all([said("c1", "bram", "Same with the black tea.", 6)]) }),
          issue(2, "Order tea from the boat", { body: "Sailors want to order before they land.", milestone: { number: 1 }, assignees: { nodes: [who("bram")] }, blockedBy: { nodes: [of(1)] } }),
        ]),
      };
    }
    return undefined;
  }
}

/** An export of Slack, as its owner downloads it. */
export function slackExport(): Buffer {
  const p = new Project("slack-export", "Slack");
  const user = (id: string, name: string, email: string) => ({ id, name: name.toLowerCase(), profile: { real_name: name, email } });
  const channel = (id: string, name: string, members: string[], purpose = "") => ({ id, name, created: 1_769_900_000, creator: "U1", is_archived: false, members, purpose: { value: purpose }, topic: { value: "" } });
  const at = (minute: number) => `${1_771_322_400 + minute * 60}.000100`;
  const json = (v: unknown) => JSON.stringify(v, null, 1);
  p.commit("Export", {
    "users.json": json([user("U1", "Ada Lund", "ada@harbour.example"), user("U2", "Bram", "bram@harbour.example"), user("U3", "Noor Vis", "noor@elsewhere.example")]),
    "channels.json": json([channel("C1", "harbour-shop", ["U1", "U2"], "The shop at the harbour")]),
    "groups.json": json([channel("G1", "harbour-money", ["U1", "U2"], "What it earns")]),
    "dms.json": json([{ id: "D1", created: 1_769_900_000, members: ["U1", "U3"] }]),
    "harbour-shop/2026-02-17.json": json([
      { type: "message", user: "U2", ts: at(0), thread_ts: at(0), text: "*The boats are early this year.* Can sailors order before they land?", reactions: [{ name: "boat", users: ["U1"], count: 1 }], reply_count: 1 },
      { type: "message", user: "U1", ts: at(4), thread_ts: at(0), text: "<@U2> I wrote it down. Let us open two weeks earlier." },
      { type: "message", user: "U1", ts: at(30), text: "The price list for spring is in the release." },
    ]),
    "harbour-money/2026-02-17.json": json([{ type: "message", user: "U1", ts: at(9), text: "We need 200 orders a week to pay for the second counter." }]),
    "D1/2026-02-17.json": json([{ type: "message", user: "U3", ts: at(12), text: "Is my order ready?" }]),
  });
  p.git("archive", "--format=zip", "-o", "slack.zip", "HEAD");
  return readFileSync(join(p.at, "slack.zip"));
}
