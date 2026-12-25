import type { RepoView } from "../../api/ops.gen";

// Addresses of the pages of this area. `at` is a branch, a tag or a commit.
const parts = (path: string): string => path.split("/").filter(Boolean).map(encodeURIComponent).join("/");
const query = (q: Record<string, string | undefined>): string => {
  const given = Object.entries(q).flatMap(([k, v]) => (v ? [[k, v]] : []));
  return given.length ? `?${new URLSearchParams(given)}` : "";
};
export const home = (repo: string): string => `/code/${encodeURIComponent(repo)}`;
export type View = "files" | "authors" | "commits" | "edit" | "add";
/** A file or folder, who wrote its lines, the commits that changed it, or a place to change it. */
export const view = (v: View, repo: string, path = "", at?: string): string => `${home(repo)}/${v}${path ? `/${parts(path)}` : ""}${query({ at })}`;
export const files = (repo: string, path = "", at?: string): string => view("files", repo, path, at);
export const commit = (repo: string, id: string): string => `${home(repo)}/commit/${id}`;
/** What runs for a repository, and what ran on one version of it. */
export const workflows = (id: string): string => `/workflows/all${query({ in: `repo:${id}` })}`;
export const checks = (id: string, commit: string): string => `/workflows/checks/${id}/${commit}`;
/** The rules of its branches. With checks, the form to ask for them is open. */
export const rules = (repo: string, checks: string[] = []): string => `${home(repo)}/rules${checks.length ? `?${new URLSearchParams(checks.map((c) => ["check", c]))}` : ""}`;
export const search = (q: string): string => `/code/~search${query({ q })}`;
/** The map of a repository, and one part of it. The part without a name is everything else. */
export const map = (repo: string): string => `${home(repo)}/map`;
export const part = (repo: string, path: string): string => `${map(repo)}?${new URLSearchParams({ part: path })}`;
export const questions = (repo: string): string => `${home(repo)}/questions`;
/** No repository can have a name like this. */
export const question = (id: string): string => `/code/~question/${id}`;
/** What could do harm in a repository, and one private report about it. */
export const security = (repo: string): string => `${home(repo)}/security`;
export const report = (id: string): string => `/code/~reports/${id}`;
export const advisory = (id: string): string => `/code/~advisories/${id}`;
export const releases = (repo: string): string => `${home(repo)}/releases`;
export const compare = (repo: string, from?: string, to?: string): string => `${home(repo)}/compare${query({ from, to })}`;

/** Proposing a branch as a pull request: to the original if this is a copy of another repository. */
export const propose = (repo: RepoView, branch: string, into?: string): string =>
  `/pulls/new${query(repo.forked_from ? { repo: repo.forked_from, from: repo.name, branch } : { repo: repo.name, branch, into: into === repo.default_branch ? undefined : into })}`;

/** `a/b/../c.md` as seen from the folder of `file`. Undefined for what is not inside the repository. */
export function beside(file: string, href: string): { path: string; rest: string } | undefined {
  if (/^([a-z][a-z0-9+.-]*:|\/\/|#)/i.test(href)) return undefined;
  const m = /^([^?#]*)(.*)$/.exec(href);
  const out = href.startsWith("/") ? [] : file.split("/").slice(0, -1);
  for (const part of (m?.[1] ?? "").split("/")) {
    if (part === "..") {
      if (out.pop() === undefined) return undefined;
    } else if (part && part !== ".") out.push(part);
  }
  try {
    return { path: out.map(decodeURIComponent).join("/"), rest: m?.[2] ?? "" };
  } catch {
    return undefined;
  }
}
