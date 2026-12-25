// What the pages of a repository share.
import { Archive, ArrowRight, GitBranch, Lock, type LucideIcon, Search } from "lucide-react";
import { type KeyboardEvent, type ReactNode, useEffect, useState } from "react";
import { Link, useNavigate, useSearchParams } from "react-router";
import { useRead } from "../../api/client";
import type { CheckedVersion, CommitView, Included, RepoView, VisibilityName } from "../../api/ops.gen";
import { list, rich, t } from "../../text";
import { Dialog, Follow, Page, Reference, Row, Rows, Tabs, Tag, Time, short, useCommand } from "../../ui";
import { CheckMark } from "../workflows/marks";
import * as links from "./links";

/** The branch, tag or commit this page is about, if its address names one. */
export const useAt = (): string | undefined => useSearchParams()[0].get("at") ?? undefined;
export const isCommit = (at: string | undefined): at is string => /^[0-9a-f]{40}$/.test(at ?? "");
export { short };

export function Visibility(p: { repo: RepoView }) {
  const words: Record<VisibilityName, string> = { public: t("Public"), organization: t("Organization"), private: t("Private"), sealed: t("Sealed") };
  return <Tag>{words[p.repo.visibility]}</Tag>;
}

export function RepoPage(p: { repo: RepoView; at: "files" | "map" | "commits" | "branches" | "releases" | "questions" | "dependencies" | "rules" | "security" | "settings"; version?: string | undefined; /** The file or folder on the page. */ path?: string; actions?: ReactNode; children: ReactNode }) {
  const { name } = p.repo;
  const tabs = [
    { key: "files", to: links.files(name, "", p.version), name: t("Files") },
    { key: "map", to: links.map(name), name: t("Map") },
    { key: "commits", to: links.view("commits", name, "", p.version), name: t("Commits") },
    { key: "branches", to: `${links.home(name)}/branches`, name: t("Branches") },
    { key: "releases", to: links.releases(name), name: t("Releases") },
    // Only a public repository can take questions from everyone.
    ...(p.repo.visibility === "public" || p.at === "questions" ? [{ key: "questions", to: links.questions(name), name: t("Questions") }] : []),
    { key: "dependencies", to: `${links.home(name)}/dependencies`, name: t("Dependencies") },
    { key: "workflows", to: links.workflows(p.repo.id), name: t("Workflows") },
    { key: "rules", to: `${links.home(name)}/rules`, name: t("Rules") },
    { key: "security", to: `${links.home(name)}/security`, name: t("Security") },
    { key: "settings", to: `${links.home(name)}/settings`, name: t("Settings") },
  ];
  // Who opens a repository comes to read it. Its rules and settings are for those who look after it.
  const often = ["files", "map", "commits", "branches"];
  return (
    <Page
      title={name}
      crumbs={[{ name: t("Code"), to: "/code" }]}
      wide
      actions={p.actions}
      more={
        <>
          <Follow subject={`repo:${p.repo.id}${p.path ? `#${p.path}` : ""}`} />
          <Visibility repo={p.repo} />
        </>
      }
      tabs={<Tabs label={t("Parts of the repository")} at={tabs.find((x) => x.key === p.at)?.to ?? ""} tabs={tabs.map((x) => ({ ...x, rare: !often.includes(x.key) }))} />}
    >
      {p.repo.state === "archived" && (
        <p className="muted archived">
          <Archive aria-hidden="true" /> {t("This repository is archived. It can be read, and not changed.")}
        </p>
      )}
      {p.repo.fix_of && (
        <p className="muted archived">
          <Lock aria-hidden="true" />{" "}
          {rich("A private copy of {repository}, in which a vulnerability is fixed. What merges here merges there in the same moment, and is no longer private.", {
            repository: (
              <Link key="r" to={links.security(p.repo.fix_of)}>
                <bdi>{p.repo.fix_of}</bdi>
              </Link>
            ),
          })}
        </p>
      )}
      {p.children}
    </Page>
  );
}

/** A button that opens a list to choose from by typing. */
export function Finder(p: {
  label: string;
  button: ReactNode;
  icon: LucideIcon;
  keys: string;
  find: (text: string, open: boolean) => { groups: { name: string; items: { name: string; to: string }[] }[]; more?: string };
}) {
  const [open, setOpen] = useState(false);
  const [text, setText] = useState("");
  const [entered, setEntered] = useState(false);
  const go = useNavigate();
  const { groups, more } = p.find(text, open);
  const close = () => {
    setEntered(false);
    setOpen(false);
    setText("");
  };
  useCommand({ id: `find:${p.label}`, name: p.label, keys: p.keys, icon: <p.icon aria-hidden="true" />, run: () => setOpen(true) });
  const first = groups.flatMap((g) => g.items)[0];
  // Whoever types faster than the answer comes still gets there.
  useEffect(() => {
    if (!entered || !first) return;
    close();
    void go(first.to);
  }, [entered, first?.to]);
  const down = (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Enter") {
      e.preventDefault();
      setEntered(true);
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      e.currentTarget.closest(".dialog")?.querySelector<HTMLElement>("a.row-main")?.focus();
    }
  };
  return (
    <>
      <button type="button" className="button finder-button" aria-haspopup="dialog" aria-keyshortcuts={p.keys} title={p.label} onClick={() => setOpen(true)}>
        <p.icon aria-hidden="true" />
        {p.button}
      </button>
      <Dialog open={open} label={p.label} onClose={close}>
        <div className="finder" onClick={(e) => (e.target as Element).closest("a") && close()}>
          <div className="field">
            <input type="text" autoFocus aria-label={p.label} placeholder={t("Type to find")} dir="auto" value={text} onChange={(e) => {
                setEntered(false);
                setText(e.target.value);
              }} onKeyDown={down} />
          </div>
          {groups.map(
            (g) =>
              g.items.length > 0 && (
                <section key={g.name}>
                  <h3 className="muted small">{g.name}</h3>
                  <Rows label={g.name}>
                    {g.items.map((x) => (
                      <Row key={x.name} title={x.name} to={x.to} />
                    ))}
                  </Rows>
                </section>
              ),
          )}
          {!first && <p className="nothing">{t("Nothing matches.")}</p>}
          {more && <p className="hint">{more}</p>}
        </div>
      </Dialog>
    </>
  );
}

/** Goes to the same page at another branch, tag or commit. */
export function VersionFinder(p: { repo: RepoView; at?: string | undefined; label?: string; keys?: string; to: (at: string) => string }) {
  const now = p.at ?? p.repo.default_branch;
  return (
    <Finder
      label={p.label ?? t("Switch branch or tag")}
      icon={GitBranch}
      keys={p.keys ?? "b"}
      button={<span className="mono">{isCommit(now) ? short(now) : now}</span>}
      find={(text, open) => {
        const found = useRead("code.find_version", { repo: p.repo.id, text }, open).data;
        const items = (names: string[] | undefined) => (names ?? []).map((name) => ({ name, to: p.to(name) }));
        const commit = /^[0-9a-f]{7,40}$/i.test(text) ? [{ name: text, to: p.to(text) }] : [];
        return {
          groups: [
            { name: t("Branches"), items: items(found?.branches) },
            { name: t("Tags"), items: items(found?.tags) },
            { name: t("Commit"), items: commit },
          ],
        };
      }}
    />
  );
}

/** Goes to a file by any letters of its path, in order. T opens it, since F follows the repository on the same page. */
export function FileFinder(p: { repo: RepoView; at?: string | undefined }) {
  return (
    <Finder
      label={t("Find a file")}
      icon={Search}
      keys="t"
      button={t("Find a file")}
      find={(text, open) => {
        const all = useRead("code.files", { repo: p.repo.id, at: p.at ?? null }, open).data;
        const items = best(all?.paths ?? [], text, 40).map((path) => ({ name: path, to: links.files(p.repo.name, path, p.at) }));
        return { groups: [{ name: t("Files"), items }], ...(all?.more ? { more: t("This version has more files than can be searched here. Open a folder to see all of it.") } : {}) };
      }}
    />
  );
}

/** Paths that have the letters in order. Those together, and those in the file's name, come first. */
export function best(paths: string[], text: string, most: number): string[] {
  const want = text.toLowerCase().replaceAll(" ", "");
  if (!want) return paths.slice(0, most);
  const scored: [number, string][] = [];
  for (const path of paths) {
    const low = path.toLowerCase();
    const name = low.slice(low.lastIndexOf("/") + 1);
    let score = name === want ? 0 : name.startsWith(want) ? 1 : name.includes(want) ? 2 : low.includes(want) ? 3 : 4;
    if (score === 4) {
      let at = -1;
      for (const c of want) {
        at = low.indexOf(c, at + 1);
        if (at < 0) break;
      }
      if (at < 0) continue;
      score = 4;
    }
    scored.push([score * 1000 + path.length, path]);
  }
  return scored
    .sort((a, b) => a[0] - b[0] || (a[1] < b[1] ? -1 : 1))
    .slice(0, most)
    .map((x) => x[1]);
}

/** The path as links to each folder on the way. */
export function PathLinks(p: { repo: RepoView; path: string; at?: string | undefined }) {
  const names = p.path.split("/").filter(Boolean);
  return (
    <nav className="path mono" dir="ltr" aria-label={t("Path")}>
      <FolderLink to={links.files(p.repo.name, "", p.at)} name={p.repo.name} last={names.length === 0} />
      {names.map((name, i) => (
        <FolderLink key={i} to={links.files(p.repo.name, names.slice(0, i + 1).join("/"), p.at)} name={name} last={i === names.length - 1} />
      ))}
    </nav>
  );
}
function FolderLink(p: { to: string; name: string; last: boolean }) {
  return (
    <>
      <Link to={p.to} aria-current={p.last ? "page" : undefined}>
        {p.name}
      </Link>
      {!p.last && <span aria-hidden="true">/</span>}
    </>
  );
}

/** How the checks went on each of these commits, for those that something checked. */
export function useChecked(repo: string, commits: string[]): Map<string, CheckedVersion> {
  const read = useRead("checks.of_versions", { repo, commits: commits.slice(0, 100) }, commits.length > 0).data;
  return new Map(read?.versions.filter((x) => x.state !== "none").map((x) => [x.commit, x]));
}
/** How they went, which leads to each of them. */
export function Checked(p: { repo: string; of: CheckedVersion }) {
  return (
    <Link className="commit-checks" to={links.checks(p.repo, p.of.commit)}>
      <CheckMark state={p.of.state} />
    </Link>
  );
}

/** How the checks went on what is shown, or the way to some where nothing tests the repository. */
export function Newest(p: { repo: RepoView; commit: string }) {
  const { repo } = p;
  const read = useRead("checks.of_versions", { repo: repo.id, commits: [p.commit] }).data;
  const version = read?.versions[0];
  const bare = version?.state === "none" && (repo.access === "write" || repo.access === "manage");
  const known = useRead("checks.offered", { repo: repo.id }, bare).data?.checks;
  if (version && version.state !== "none")
    return (
      <p className="newest-checks">
        <span className="muted">{t("Checks")}</span> <Checked repo={repo.id} of={version} />
        {version.failed.length > 0 && <span className="mono small">{list(version.failed)}</span>}
        <Link className="mono muted small finger" to={links.commit(repo.name, p.commit)}>
          {short(p.commit)}
        </Link>
      </p>
    );
  if (!bare || known?.length !== 0) return null;
  return (
    <p className="newest-checks muted">
      {t("Nothing tests this repository yet.")}
      <Link className="finger" to={links.workflows(repo.id)}>
        {t("Set up checks")}
      </Link>
    </p>
  );
}

export function CommitRows(p: { repo: RepoView; commits: CommitView[]; label: string }) {
  const checked = useChecked(p.repo.id, p.commits.map((c) => c.id));
  const how = (id: string) => {
    const of = checked.get(id);
    return of && <Checked repo={p.repo.id} of={of} />;
  };
  return (
    <Rows label={p.label}>
      {p.commits.map((c) => (
        <Row
          key={c.id}
          title={c.title || t("No message")}
          to={links.commit(p.repo.name, c.id)}
          meta={
            <>
              <bdi>{c.author.name}</bdi>, <Time at={c.author.at} />
            </>
          }
          status={<span className="commit-ends">{how(c.id)} <span className="mono muted small">{short(c.id)}</span></span>}
        />
      ))}
    </Rows>
  );
}
export const Arrow = () => <ArrowRight className="flip" aria-hidden="true" />;

/** The pull request that brought something, where its evidence is, and the tickets it was for. */
export function Behind(p: { why: Included }) {
  return (
    <span className="code-behind">
      <Reference subject={p.why.subject} />
      {p.why.tickets.map((x) => (
        <Reference key={x} subject={x} plain />
      ))}
    </span>
  );
}
