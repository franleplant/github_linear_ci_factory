import { GitBranch, GitCompare, Tag as TagIcon, Trash2 } from "lucide-react";
import { Link, useNavigate } from "react-router";
import { type Refused, useAll, useRead, useStart } from "../../api/client";
import type { Author, Branch, ProposedBranch, RepoView } from "../../api/ops.gen";
import { number, plural, t } from "../../text";
import { Act, By, Loaded, Menu, Notice, Reference, Row, Rows, Section, Tag, Time, toast } from "../../ui";
import { RepoPage, short } from "./parts";
import { SignedBy } from "./Signing";
import * as links from "./links";

const at = (id: string, by: Author, when: number) => (
  <>
    <span className="mono">{short(id)}</span>, <By of={by} /> <Time at={when} />
  </>
);
const gone = (b: { name: string; commit: string }) => ({ name: `refs/heads/${b.name}`, from: b.commit });
const back = (b: { name: string; commit: string }) => ({ name: `refs/heads/${b.name}`, to: b.commit });
/** So many are moved at a time. */
const MOST = 1000;

/** What is still worked on comes first, and what is done last, with one button to clear it away. */
function Listed(p: { repo: RepoView; branches: Branch[] }) {
  const { repo } = p;
  const proposed = useRead("pulls.branches", { repo: repo.id });
  const writes = repo.access === "write" || repo.access === "manage";
  if (proposed.isPending) return null;
  const pulls = new Map((proposed.data?.items ?? []).map((x) => [x.name, x]));
  const group = (b: Branch) => {
    const x = pulls.get(b.name);
    if (b.default || b.protected || (x && x.state !== "merged" && x.state !== "closed")) return "open";
    // It may have moved since the other answer.
    return x?.done && x.commit === b.commit ? "done" : "rest";
  };
  const done = p.branches.filter((b) => group(b) === "done").slice(0, MOST);
  const groups = [
    { key: "open", name: t("In use"), about: null },
    { key: "rest", name: t("Without an open pull request"), about: null },
    { key: "done", name: t("Done"), about: t("All that is on these has merged, and nothing open builds on them.") },
  ].map((g) => ({ ...g, all: p.branches.filter((b) => group(b) === g.key).toSorted((a, b) => Number(b.default) - Number(a.default) || b.moved_at - a.moved_at) }));
  return groups.map(
    (g) =>
      g.all.length > 0 && (
        <Section
          key={g.key}
          title={g.name}
          note={number(g.all.length)}
          actions={
            g.key === "done" &&
            writes &&
            done.length > 1 && (
              <Act
                op="code.push"
                label={plural(done.length, { one: "Delete {n} branch", other: "Delete all {n}" })}
                done={t("Branches deleted")}
                input={{ repo: repo.id, moves: done.map(gone) }}
                undo={() => ({ op: "code.push", input: { repo: repo.id, moves: done.map(back) } })}
              />
            )
          }
        >
          {g.about && <p className="muted">{g.about}</p>}
          {g.key === "done" && repo.access === "manage" && !repo.delete_merged && repo.state === "active" && (
            <p>
              <Act op="code.edit_repository" input={{ repo: repo.id, delete_merged: true }} label={t("Delete them by themselves")} done={t("From now on, a branch goes once it merged")} undo={() => ({ op: "code.edit_repository", input: { repo: repo.id, delete_merged: false } })} />
            </p>
          )}
          <Rows label={g.name} cells={3}>
            {g.all.map((x) => (
              <OneBranch key={x.name} repo={repo} branch={x} pull={pulls.get(x.name)} writes={writes} />
            ))}
          </Rows>
        </Section>
      ),
  );
}
function OneBranch(p: { repo: RepoView; branch: Branch; pull: ProposedBranch | undefined; writes: boolean }) {
  const { repo, branch: x } = p;
  const go = useNavigate();
  const start = useStart();
  const problem = (e: Refused) => toast({ text: e.refusal.message, problem: true });
  // It can be undone from the message, which puts the branch back at the same commit.
  const remove = () =>
    void start("code.push", { repo: repo.id, moves: [gone(x)] }).then(
      () => toast({ text: t("Branch deleted"), undo: () => void start("code.push", { repo: repo.id, moves: [back(x)] }).catch(problem) }),
      problem,
    );
  return (
    <Row
      lead={<GitBranch aria-hidden="true" />}
      title={x.name}
      to={links.files(repo.name, "", x.name)}
      cells={[
        <>
          {x.default && <Tag>{t("Default")}</Tag>}
          {x.decided_by && <Tag long>{t("Decided by {host}", { host: x.decided_by })}</Tag>}
          {x.protected && <Tag tone="active">{t("Protected")}</Tag>}
          {p.pull ? <Reference subject={`pull:${p.pull.pull}`} /> : <span className="mono">{short(x.commit)}</span>}
        </>,
        <By key="by" of={x.moved_by} />,
        <Time key="at" at={x.moved_at} style="age" />,
      ]}
      actions={
        !x.default && (
          <Menu
            label={t("What to do with {name}", { name: x.name })}
            choices={[
              { name: t("Compare"), icon: <GitCompare aria-hidden="true" />, run: () => void go(links.compare(repo.name, repo.default_branch, x.name)) },
              ...(p.writes ? [{ name: t("Delete"), icon: <Trash2 aria-hidden="true" />, run: remove }] : []),
            ]}
          />
        )
      }
    />
  );
}

export function Branches(p: { repo: RepoView; tags?: boolean }) {
  const { repo } = p;
  const branches = useAll("code.branches", { repo: repo.id }, !p.tags);
  const tags = useAll("code.tags", { repo: repo.id }, p.tags ?? false);
  return (
    <RepoPage
      repo={repo}
      at="branches"
      actions={
        !repo.empty && (
          <Link className="button" to={links.compare(repo.name)}>
            <GitCompare aria-hidden="true" />
            {t("Compare")}
          </Link>
        )
      }
    >
      <div className="code-choose" role="group" aria-label={t("What to list")}>
        <Link className="button" to={`${links.home(repo.name)}/branches`} aria-current={!p.tags}>
          {t("Branches")}
        </Link>
        <Link className="button" to={`${links.home(repo.name)}/tags`} aria-current={p.tags ?? false}>
          {t("Tags")}
        </Link>
      </div>
      {p.tags ? (
        <Loaded
          read={tags}
          empty={(r) =>
            r.items.length === 0 && (
              <Notice title={t("No tags yet")}>
                <p>{t("A tag names one commit for good, such as a version. Push one with git push origin v1.0.")}</p>
              </Notice>
            )
          }
        >
          {(r) => (
            <Rows label={t("Tags")}>
              {r.items.map((x) => (
                <Row key={x.name} lead={<TagIcon aria-hidden="true" />} title={x.name} to={links.files(repo.name, "", x.name)} meta={at(x.target, x.moved_by, x.moved_at)} status={x.signed.state !== "no" && <SignedBy signed={x.signed} />} />
              ))}
            </Rows>
          )}
        </Loaded>
      ) : (
        <Loaded
          read={branches}
          empty={(r) =>
            r.items.length === 0 && (
              <Notice title={t("No branches yet")}>
                <p>{t("The first one appears when something is pushed.")}</p>
              </Notice>
            )
          }
        >
          {(r) => <Listed repo={repo} branches={r.items} />}
        </Loaded>
      )}
    </RepoPage>
  );
}
