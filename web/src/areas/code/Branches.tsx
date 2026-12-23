import { GitBranch, GitCompare, Tag as TagIcon } from "lucide-react";
import { Link } from "react-router";
import { useRead } from "../../api/client";
import type { RepoView } from "../../api/ops.gen";
import { t } from "../../text";
import { Act, Loaded, Notice, Row, Rows, Tag, Time, useNames } from "../../ui";
import { RepoPage, short } from "./parts";
import { SignedBy } from "./Signing";
import * as links from "./links";

export function Branches(p: { repo: RepoView; tags?: boolean }) {
  const { repo } = p;
  const name = useNames();
  const branches = useRead("code.branches", { repo: repo.id }, !p.tags);
  const tags = useRead("code.tags", { repo: repo.id }, p.tags ?? false);
  const writes = repo.access === "write" || repo.access === "manage";
  const at = (id: string, by: string, when: number) => (
    <>
      <span className="mono">{short(id)}</span>, <bdi>{name(by)}</bdi>, <Time at={when} />
    </>
  );
  return (
    <RepoPage
      repo={repo}
      at="branches"
      actions={
        <Link className="button" to={links.compare(repo.name)}>
          <GitCompare aria-hidden="true" />
          {t("Compare")}
        </Link>
      }
    >
      <div className="choose" role="group" aria-label={t("What to list")}>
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
          {(r) => (
            <Rows label={t("Branches")}>
              {r.items.map((x) => (
                <Row
                  key={x.name}
                  lead={<GitBranch aria-hidden="true" />}
                  title={x.name}
                  to={links.files(repo.name, "", x.name)}
                  meta={at(x.commit, x.moved_by, x.moved_at)}
                  status={
                    <span className="tags">
                      {x.default && <Tag>{t("Default")}</Tag>}
                      {x.decided_by && <Tag>{t("Decided by {host}", { host: x.decided_by })}</Tag>}
                      {x.protected && <Tag tone="active">{t("Protected")}</Tag>}
                    </span>
                  }
                  actions={
                    !x.default && (
                      <>
                        <Link className="button" to={links.compare(repo.name, repo.default_branch, x.name)}>
                          {t("Compare")}
                        </Link>
                        {writes && (
                          <Act
                            op="code.push"
                            label={t("Delete")}
                            done={t("Branch deleted")}
                            input={{ repo: repo.id, moves: [{ name: `refs/heads/${x.name}`, from: x.commit }] }}
                            undo={() => ({ op: "code.push", input: { repo: repo.id, moves: [{ name: `refs/heads/${x.name}`, to: x.commit }] } })}
                          />
                        )}
                      </>
                    )
                  }
                />
              ))}
            </Rows>
          )}
        </Loaded>
      )}
    </RepoPage>
  );
}
