// Plumbline's own repository at GitHub, for moving it into Plumbline.
//
// The commits and pull requests are the real ones, read from GitHub when this starts. An import asks
// GitHub's newer interface, which needs a key even for what is public. So without a key this answers
// for it, with what the older interface says about every pull request. That leaves out who merged it,
// and comments and reviews, of which this repository has hardly any.
import { execFileSync } from "node:child_process";
import { join } from "node:path";
import { KEY, Service } from "./elsewhere";

export const OURS = "franleplant/github_linear_ci_factory";
const none = { nodes: [], pageInfo: { hasNextPage: false, endCursor: null } };
type Person = { login: string; type: string } | null;
type Pull = {
  number: number;
  title: string;
  body: string | null;
  html_url: string;
  created_at: string;
  closed_at: string | null;
  merged_at: string | null;
  merge_commit_sha: string | null;
  state: string;
  draft: boolean;
  user: Person;
  base: { ref: string };
  head: { ref: string; sha: string; repo: { full_name: string; owner: { login: string } } | null };
};

/** Asks the real GitHub. Curl goes the way out that this computer is set up for. */
function ask<T>(path: string): T {
  const token = process.env.GITHUB_TOKEN;
  const said = execFileSync("curl", ["-sSf", "--retry", "3", ...(token ? ["-H", `authorization: Bearer ${token}`] : []), `https://api.github.com/repos/${OURS}${path}`], { encoding: "utf8", maxBuffer: 1 << 28 });
  return JSON.parse(said) as T;
}

export class Ours extends Service {
  readonly key = KEY;
  private readonly about = ask<{ description: string | null; created_at: string; owner: Person }>("");
  readonly pulls: Pull[] = [];
  constructor() {
    super(OURS, {});
    // With the commits of every pull request, which GitHub keeps next to the branches.
    execFileSync("git", ["clone", "-q", "--mirror", `https://github.com/${OURS}.git`, join(this.folder, `${OURS}.git`)], { stdio: "pipe" });
    for (let page = 1; ; page++) {
      const more = ask<Pull[]>(`/pulls?state=all&sort=created&direction=asc&per_page=100&page=${page}`);
      this.pulls.push(...more);
      if (more.length < 100) break;
    }
  }
  protected releases() {
    return [];
  }
  protected repository(q: string, { n, after }: { n: number; after: string | null }): unknown {
    const who = (p: Person) => p && { __typename: p.type, login: p.login };
    if (q.includes("hasWikiEnabled"))
      return { id: "R1", name: OURS.split("/")[1], description: this.about.description, url: `${this.address}/${OURS}`, createdAt: this.about.created_at, isPrivate: false, isArchived: false, isEmpty: false, hasWikiEnabled: false, discussions: { totalCount: 0 }, author: who(this.about.owner) };
    if (q.includes("milestones(first")) return { milestones: none };
    if (q.includes("issues(first")) return { issues: none };
    if (!q.includes("pullRequests(first")) return undefined;
    const from = Number(after ?? 0);
    const nodes = this.pulls.slice(from, from + n).map((p) => ({
      number: p.number,
      title: p.title,
      body: p.body ?? "",
      url: p.html_url,
      createdAt: p.created_at,
      closedAt: p.closed_at,
      mergedAt: p.merged_at,
      state: p.merged_at ? "MERGED" : p.state.toUpperCase(),
      isDraft: p.draft,
      isCrossRepository: p.head.repo?.full_name !== OURS,
      author: who(p.user),
      mergedBy: null,
      mergeCommit: p.merged_at ? { oid: p.merge_commit_sha } : null,
      baseRefName: p.base.ref,
      headRefName: p.head.ref,
      headRefOid: p.head.sha,
      headRepositoryOwner: { login: p.head.repo?.owner.login ?? "" },
      reviewRequests: { nodes: [] },
      closingIssuesReferences: { nodes: [] },
      comments: none,
      reviews: none,
      reviewThreads: none,
    }));
    const next = from + nodes.length;
    return { pullRequests: { nodes, pageInfo: { hasNextPage: next < this.pulls.length, endCursor: String(next) } } };
  }
}
