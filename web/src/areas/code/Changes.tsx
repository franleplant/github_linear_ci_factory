import { GitPullRequest } from "lucide-react";
import { type ReactNode, useState } from "react";
import { Link, useParams, useSearchParams } from "react-router";
import { useRead } from "../../api/client";
import type { Changes, FileChange, Ops, RepoView } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { ChangedLines, Counts, Facts, Loaded, Notice, ObjectPage, Said, Section, Side, Tag, Time } from "../../ui";
import { Arrow, Behind, CommitRows, RepoPage, VersionFinder, short } from "./parts";
import { SignedBy } from "./Signing";
import * as links from "./links";

type FileDiff = Ops["code.diff"]["output"];

/** Files opened without being asked. The rest open when pressed. */
const OPEN = 20;

function OneChange(p: { file: FileChange; first: boolean; to: string; lines: (path: string, open: boolean) => ReturnType<typeof useRead<"code.diff">> }) {
  const { file } = p;
  const [open, setOpen] = useState(p.first && (file.lines_added ?? 0) + (file.lines_removed ?? 0) < 1500);
  const read = p.lines(file.path, open);
  const whole = file.after && (
    <Link className="muted small open-file" to={p.to}>
      {t("Open the whole file")}
    </Link>
  );
  const show = (d: FileDiff): ReactNode => {
    if (!d.parts) return <p className="nothing">{t("Not text, or too large to compare here.")}</p>;
    if (d.parts.length === 0) return <p className="nothing">{file.moved_from ? t("Moved without changes.") : t("The lines are the same. Only whether it can be run changed.")}</p>;
    return (
      <>
        <ChangedLines parts={d.parts} path={file.path} />
        {d.cut && <p className="nothing">{t("There are more changed lines than can be shown here.")}</p>}
      </>
    );
  };
  return (
    <details className="change" id={`file-${file.path}`} open={open} onToggle={(e) => setOpen(e.currentTarget.open)}>
      <summary>
        <span className="mono" dir="ltr">
          {file.moved_from && <span className="muted">{file.moved_from} → </span>}
          {file.path}
        </span>
        {!file.before && <Tag tone="good">{t("New")}</Tag>}
        {!file.after && <Tag tone="bad">{t("Deleted")}</Tag>}
        {file.moved_from && <Tag>{t("Moved")}</Tag>}
        <Counts added={file.lines_added} removed={file.lines_removed} />
      </summary>
      {open && (
        <Loaded read={read}>
          {(d) => (
            <>
              {show(d)}
              {whole}
            </>
          )}
        </Loaded>
      )}
    </details>
  );
}

/** Every file that differs, with its lines. */
export function FileChanges(p: { changes: Changes; fileAt: (path: string) => string; lines: (path: string, open: boolean) => ReturnType<typeof useRead<"code.diff">> }) {
  const { files, total } = p.changes;
  const sum = (k: "lines_added" | "lines_removed") => files.reduce((n, f) => n + (f[k] ?? 0), 0);
  if (total === 0) return <p className="muted">{t("No files differ.")}</p>;
  return (
    <div className="changes">
      <p className="muted small">
        {plural(total, { one: "{n} file", other: "{n} files" })} <Counts added={sum("lines_added")} removed={sum("lines_removed")} />
      </p>
      {files.map((f, i) => (
        <OneChange key={f.path} file={f} first={i < OPEN} to={p.fileAt(f.path)} lines={p.lines} />
      ))}
      {total > files.length && <p className="muted">{plural(total - files.length, { one: "{n} more file changed and is not listed.", other: "{n} more files changed and are not listed." })}</p>}
    </div>
  );
}

export function OneCommit(p: { repo: RepoView }) {
  const { id = "" } = useParams();
  const { repo } = p;
  const read = useRead("code.commit", { repo: repo.id, commit: id });
  return (
    <Loaded read={read}>
      {(c) => (
        <ObjectPage
          subject={`commit:${repo.id}/${c.id}`}
          id={short(c.id)}
          title={c.title || t("No message")}
          crumbs={[
            { name: t("Code"), to: "/code" },
            { name: repo.name, to: links.home(repo.name) },
            { name: t("Commits"), to: links.view("commits", repo.name) },
          ]}
          facts={
            <>
              <bdi title={t("As written in the commit: {email}", { email: c.author.email })}>{c.author.name}</bdi>
              <Time at={c.author.at} />
              {/* Why it was done is there. */}
              {c.brought && <Behind why={c.brought} />}
            </>
          }
          more={
            <Link className="button" to={links.files(repo.name, "", c.id)}>
              {t("Browse files")}
            </Link>
          }
          side={
            <Side title={t("Details")}>
              <Facts
                facts={[
                  [t("Commit"), <span key="c" className="mono">{c.id}</span>],
                  ...c.parents.map((x): [string, ReactNode] => [
                    t("After"),
                    <Link key={x} className="mono" to={links.commit(repo.name, x)}>
                      {short(x)}
                    </Link>,
                  ]),
                  ...(c.committer && c.signed.state !== "by_plumbline" ? [[t("Added by"), <bdi key="by">{c.committer.name}</bdi>] as [string, ReactNode]] : []),
                  [t("Signature"), <SignedBy key="signed" signed={c.signed} />],
                  [
                    t("Checks"),
                    <Link key="checks" to={links.checks(repo.id, c.id)}>
                      {t("What ran on this version")}
                    </Link>,
                  ],
                  ...c.branches.map((b): [string, ReactNode] => [
                    t("Branch"),
                    <Link key={b} className="mono" to={links.files(repo.name, "", b)}>
                      {b}
                    </Link>,
                  ]),
                ]}
              />
            </Side>
          }
        >
          {c.body && <Said text={c.body} />}
          <Section title={t("Changes")}>
            <FileChanges
              changes={c.changes}
              fileAt={(path) => links.files(repo.name, path, c.id)}
              lines={(path, open) => useRead("code.commit_diff", { repo: repo.id, commit: c.id, path }, open) as ReturnType<typeof useRead<"code.diff">>}
            />
          </Section>
        </ObjectPage>
      )}
    </Loaded>
  );
}

export function Comparison(p: { repo: RepoView }) {
  const [q] = useSearchParams();
  const { repo } = p;
  const from = q.get("from") ?? repo.default_branch;
  const to = q.get("to") ?? repo.default_branch;
  const read = useRead("code.compare", { repo: repo.id, from, to }, !repo.empty);
  // Only a branch can be proposed, and only what goes into a branch.
  // The first page: what is typed narrows them down.
  const one = useRead("code.branches", { repo: repo.id, starting: to }, !repo.empty);
  const other = useRead("code.branches", { repo: repo.id, starting: from }, !repo.empty);
  const both = one.data?.items.some((b) => b.name === to) && other.data?.items.some((b) => b.name === from);
  const proposes = both && (read.data?.ahead ?? 0) > 0 && repo.state === "active";
  if (repo.empty)
    return (
      <RepoPage repo={repo} at="branches">
        <Notice title={t("No commits yet")}>
          <p>{t("Once something is pushed, its versions can be compared here.")}</p>
        </Notice>
      </RepoPage>
    );
  return (
    <RepoPage
      repo={repo}
      at="branches"
      actions={
        proposes && (
          <Link className="button primary" to={links.propose(repo, to, from)}>
            <GitPullRequest aria-hidden="true" />
            {t("Open pull request")}
          </Link>
        )
      }
    >
      <div className="where">
        <VersionFinder repo={repo} at={from} label={t("Compare from")} keys="[" to={(x) => links.compare(repo.name, x, to)} />
        <Arrow />
        <VersionFinder repo={repo} at={to} label={t("Compare to")} keys="]" to={(x) => links.compare(repo.name, from, x)} />
      </div>
      <Loaded
        read={read}
        empty={(c) =>
          c.ahead === 0 && (
            <Notice title={t("Nothing new")}>
              <p>{from === to ? t("Choose two different branches, tags or commits.") : t("{from} already has every commit of {to}. Swap them to see what {to} lacks.", { from, to })}</p>
              {from !== to && (
                <Link className="button" to={links.compare(repo.name, to, from)}>
                  {t("Swap them")}
                </Link>
              )}
            </Notice>
          )
        }
      >
        {(c) => (
          <>
            <p className="muted">
              {plural(c.ahead, { one: "{n} commit is only on {to}.", other: "{n} commits are only on {to}." }, { to })}{" "}
              {c.behind > 0 && plural(c.behind, { one: "It lacks {n} commit of {from}.", other: "It lacks {n} commits of {from}." }, { from })}
            </p>
            <Section title={t("Commits")}>
              <CommitRows repo={repo} commits={c.commits} label={t("Commits")} />
            </Section>
            <Section title={t("Changes")}>
              <FileChanges
                changes={c.changes}
                fileAt={(path) => links.files(repo.name, path, c.to)}
                lines={(path, open) => useRead("code.diff", { repo: repo.id, from: c.from, to: c.to, path }, open)}
              />
            </Section>
          </>
        )}
      </Loaded>
    </RepoPage>
  );
}
