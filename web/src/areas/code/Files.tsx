import { CornerDownLeft, Download, File as FileIcon, FileSymlink, Folder as FolderIcon, FolderGit2, Link2, UserRoundPen } from "lucide-react";
import { type ReactNode, useCallback, useMemo, useState } from "react";
import { Link, useLocation, useNavigate, useParams } from "react-router";
import { cloneUrl, rawUrl, useRead } from "../../api/client";
import type { Ops, RepoView, What } from "../../api/ops.gen";
import { number, plural, t } from "../../text";
import { Code, CodeSnippet, Diagram, Dialog, Loaded, Menu, Notice, Said, Time, rangeHash, rangeIn, toast, useCommand } from "../../ui";
import { Notebook } from "./Notebook";
import { FileFinder, PathLinks, RepoPage, VersionFinder, short, useAt } from "./parts";
import * as links from "./links";

type BlameView = Ops["code.blame"]["output"];
type FileView = Ops["code.file"]["output"];
type FolderView = Ops["code.folder"]["output"];

const icons: Record<What, typeof FileIcon> = { folder: FolderIcon, file: FileIcon, program: FileIcon, link: FileSymlink, submodule: FolderGit2 };

/** What to do with a repository that nothing was pushed to. */
function Empty(p: { repo: RepoView }) {
  const url = cloneUrl(p.repo.name);
  return (
    <Notice title={t("Nothing has been pushed yet")}>
      <p>{t("Push a project you already have. Git asks for a password: give it an access token, with any user name.")}</p>
      <CodeSnippet language="sh" text={`git remote add origin ${url}\ngit push -u origin ${p.repo.default_branch}`} />
    </Notice>
  );
}

function Clone(p: { repo: RepoView }) {
  const url = cloneUrl(p.repo.name);
  const copy = async () => {
    await navigator.clipboard.writeText(url);
    toast({ text: t("Address copied") });
  };
  return (
    <button type="button" className="button" title={t("The address is {url}", { url })} onClick={() => void copy()}>
      <Link2 aria-hidden="true" />
      {t("Copy address for Git")}
    </button>
  );
}

function Listing(p: { repo: RepoView; path: string; at: string | undefined; folder: FolderView }) {
  const { items, commits } = p.folder;
  const inside = (name: string) => (p.path ? `${p.path}/${name}` : name);
  const up = p.path.split("/").slice(0, -1).join("/");
  return (
    <table className="listing">
      <thead className="unseen">
        <tr>
          <th>{t("Name")}</th>
          <th>{t("Last change")}</th>
          <th>{t("When")}</th>
        </tr>
      </thead>
      <tbody>
        {p.path && (
          <tr>
            <td colSpan={3}>
              <Link to={links.files(p.repo.name, up, p.at)}>
                <CornerDownLeft aria-hidden="true" className="flip" />
                {t("Folder above")}
              </Link>
            </td>
          </tr>
        )}
        {items.map((x) => {
          const Icon = icons[x.what];
          const c = x.changed ? commits[x.changed] : undefined;
          return (
            <tr key={x.name}>
              <td>
                <Link to={links.files(p.repo.name, inside(x.name), p.at)} data-what={x.what}>
                  <Icon aria-hidden="true" />
                  <span dir="auto">{x.name}</span>
                </Link>
              </td>
              <td>
                {c && (
                  <Link className="muted" to={links.commit(p.repo.name, c.id)} dir="auto">
                    {c.title}
                  </Link>
                )}
              </td>
              <td className="muted">{c && <Time at={c.author.at} />}</td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}

/** Markdown next to other files: its links and images are those of the same version. */
function Written(p: { repo: RepoView; path: string; at: string; version: string | undefined; text: string }) {
  const resolve = (href: string, kind: "link" | "image") => {
    const to = links.beside(p.path, href);
    if (!to) return href;
    return kind === "image" ? rawUrl(p.repo.name, p.at, to.path) : links.files(p.repo.name, to.path, p.version) + (to.rest.startsWith("#") ? to.rest : "");
  };
  return <Said text={p.text} resolve={resolve} />;
}

function Readme(p: { repo: RepoView; path: string; at: string; version: string | undefined }) {
  const read = useRead("code.file", { repo: p.repo.id, at: p.at, path: p.path });
  const text = read.data?.text;
  if (!text) return null;
  const name = p.path.split("/").pop() ?? "";
  return (
    <section>
      <h2 dir="auto">{name}</h2>
      <div className="sheet">{/\.(md|markdown)$/i.test(name) ? <Written {...p} text={text} /> : <pre dir="auto">{text}</pre>}</div>
    </section>
  );
}

const pretty = /\.(md|markdown|ipynb|mmd|mermaid|svg)$/i;
function Pretty(p: { repo: RepoView; file: FileView; at: string | undefined; text: string }) {
  const { path, commit } = p.file;
  if (/\.ipynb$/i.test(path)) return <Notebook text={p.text} />;
  if (/\.svg$/i.test(path)) return <Picture repo={p.repo} file={p.file} />;
  return <div className="sheet">{/\.(md|markdown)$/i.test(path) ? <Written repo={p.repo} path={path} at={commit} version={p.at} text={p.text} /> : <Diagram text={p.text} />}</div>;
}
function Picture(p: { repo: RepoView; file: FileView }) {
  return (
    <div className="sheet picture">
      <img src={rawUrl(p.repo.name, p.file.commit, p.file.path)} alt={p.file.path.split("/").pop()} />
    </div>
  );
}

const size = (n: number): string => (n < 1000 ? plural(n, { one: "{n} byte", other: "{n} bytes" }) : number(n / (n < 1e6 ? 1000 : 1e6), { style: "unit", unit: n < 1e6 ? "kilobyte" : "megabyte", maximumFractionDigits: 1 }));

/** Who wrote each group of lines, for beside the code. */
function useAuthors(repo: RepoView, blame: BlameView | undefined): ((line: number) => ReactNode) | undefined {
  return useMemo(() => {
    if (!blame) return undefined;
    const starts = new Map(blame.pieces.map((x) => [x.line, x]));
    return (n) => {
      const piece = starts.get(n);
      if (!piece) return null;
      const c = piece.commit ? blame.commits[piece.commit] : undefined;
      if (!c) return t("Older than was looked at");
      return (
        <Link to={links.commit(repo.name, c.id)} title={t("{title}, by {name}", { title: c.title, name: c.author.name })}>
          <span dir="auto">{c.title}</span>
          <Time at={c.author.at} />
        </Link>
      );
    };
  }, [repo.name, blame]);
}

function GoToLine(p: { onGo: (line: number) => void }) {
  const [open, setOpen] = useState(false);
  useCommand({ id: "go-to-line", name: t("Go to line"), keys: "l", run: () => setOpen(true) });
  return (
    <Dialog open={open} label={t("Go to line")} onClose={() => setOpen(false)}>
      <form
        className="form"
        onSubmit={(e) => {
          e.preventDefault();
          const line = Number(new FormData(e.currentTarget).get("line"));
          setOpen(false);
          if (line > 0) p.onGo(line);
        }}
      >
        <div className="field">
          <input name="line" type="number" min={1} autoFocus aria-label={t("Line")} />
        </div>
        <div className="end">
          <button type="submit" className="button primary">
            {t("Go")}
          </button>
        </div>
      </form>
    </Dialog>
  );
}

function OneFile(p: { repo: RepoView; path: string; at: string | undefined; file: FileView; authors: boolean }) {
  const { file, path, repo, at } = p;
  const { hash } = useLocation();
  const go = useNavigate();
  const here = rangeIn(hash);
  const canBePretty = pretty.test(path) && file.text != null;
  const plain = useLocation().search.includes("plain=");
  const isPretty = canBePretty && !p.authors && !plain && !here;
  const blame = useRead("code.blame", { repo: repo.id, at: file.commit, path }, p.authors && file.text != null);
  const beside = useAuthors(repo, blame.data);
  const onHere = useCallback((r: { from: number; to: number }) => void go({ hash: rangeHash(r), search: location.search }, { replace: true, preventScrollReset: true }), [go]);
  const lines = file.text == null ? 0 : file.text.split("\n").length - (file.text.endsWith("\n") ? 1 : 0);
  // The commit and not the branch, so that it shows these same lines for good.
  const lasting = async () => {
    const to = links.files(repo.name, path, file.commit);
    await navigator.clipboard.writeText(`${location.origin}${location.pathname.split("/code/")[0]}${to}${here ? rangeHash(here) : ""}`);
    toast({ text: here ? t("Link to these lines copied. It keeps showing them as they are now.") : t("Link to this version copied") });
  };
  useCommand({ id: "copy-link", name: t("Copy lasting link"), keys: "y", icon: <Link2 aria-hidden="true" />, run: () => void lasting() });
  const raw = rawUrl(repo.name, file.commit, path);
  const other = p.authors ? links.files(repo.name, path, at) : links.view("authors", repo.name, path, at);
  return (
    <section className="file">
      <h2 className="unseen" dir="auto">{path.split("/").pop()}</h2>
      <header>
        <span className="muted small tabular">
          {file.text != null && <>{plural(lines, { one: "{n} line", other: "{n} lines" })}, </>}
          {size(file.size)}
          {file.what === "program" && <>, {t("can be run")}</>}
          {here && <>. {here.from === here.to ? t("Line {n} is marked", { n: here.from }) : t("Lines {from} to {to} are marked", here)}</>}
        </span>
        <div className="actions">
          {canBePretty && !p.authors && (
            <Link className="button" to={{ search: new URLSearchParams({ ...(at ? { at } : {}), ...(isPretty ? { plain: "1" } : {}) }).toString() }}>
              {isPretty ? t("Show as text") : t("Show as page")}
            </Link>
          )}
          {file.text != null && (
            <Link className="button" to={other + (here ? rangeHash(here) : "")} replace>
              <UserRoundPen aria-hidden="true" />
              {p.authors ? t("Hide authors") : t("Who wrote this")}
            </Link>
          )}
          <button type="button" className="button" onClick={() => void lasting()}>
            <Link2 aria-hidden="true" />
            {t("Copy lasting link")}
          </button>
          <Menu
            choices={[
              { name: t("History of this file"), run: () => void go(links.view("commits", repo.name, path, at)) },
              { name: t("Download"), icon: <Download aria-hidden="true" />, run: () => open(raw) },
            ]}
          />
        </div>
      </header>
      {file.text != null ? (
        isPretty ? (
          <Pretty repo={repo} file={file} at={at} text={file.text} />
        ) : (
          <>
            <GoToLine onGo={(n) => onHere({ from: n, to: n })} />
            {p.authors && blame.isPending && <p className="muted small">{t("Looking through history")}</p>}
            <Code text={file.text} path={path} here={here} onHere={onHere} {...(beside ? { beside } : {})} />
          </>
        )
      ) : file.media.startsWith("image/") ? (
        <Picture repo={repo} file={file} />
      ) : file.media.startsWith("video/") ? (
        <video className="sheet" controls src={raw} />
      ) : (
        <Notice title={file.what === "submodule" ? t("A commit of another repository") : file.size > 2 << 20 ? t("Too large to show here") : t("Not a text file")}>
          {file.what === "submodule" ? (
            <p className="mono">{file.id}</p>
          ) : (
            <a className="button" href={raw} download>
              <Download aria-hidden="true" />
              {t("Download {size}", { size: size(file.size) })}
            </a>
          )}
        </Notice>
      )}
    </section>
  );
}

/** A folder or file at a version. The address does not say which it is, so the folder is asked for first. */
export function Files(p: { repo: RepoView; authors?: boolean }) {
  const { "*": path = "" } = useParams();
  const at = useAt();
  const { repo } = p;
  const input = { repo: repo.id, at: at ?? null, path };
  const folder = useRead("code.folder", input, !repo.empty && !p.authors);
  // A path that is no folder is refused as such, and one that is not there as missing.
  const isFile = p.authors || folder.error?.refusal.code === "invalid";
  const file = useRead("code.file", input, !repo.empty && isFile);
  if (repo.empty)
    return (
      <RepoPage repo={repo} at="files">
        <Empty repo={repo} />
      </RepoPage>
    );
  const top = (
    <div className="where">
      <VersionFinder repo={repo} at={at} to={(x) => links.files(repo.name, path, x)} />
      <PathLinks repo={repo} path={path} at={at} />
      <span className="actions">
        <FileFinder repo={repo} at={at} />
        {!path && <Clone repo={repo} />}
      </span>
    </div>
  );
  return (
    <RepoPage repo={repo} at="files" version={at} path={path}>
      {!path && repo.description && <p dir="auto">{repo.description}</p>}
      {top}
      {isFile ? (
        <Loaded read={file}>{(f) => <OneFile repo={repo} path={path} at={at} file={f} authors={p.authors ?? false} />}</Loaded>
      ) : (
        <Loaded read={folder}>
          {(f) => (
            <>
              <Listing repo={repo} path={path} at={at} folder={f} />
              {f.readme && <Readme repo={repo} path={f.readme} at={f.commit} version={at} />}
              <p className="muted small">
                {t("At commit")}{" "}
                <Link className="mono" to={links.commit(repo.name, f.commit)}>
                  {short(f.commit)}
                </Link>
              </p>
            </>
          )}
        </Loaded>
      )}
    </RepoPage>
  );
}
