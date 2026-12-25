// What could do harm in a repository: packages with known vulnerabilities, and credentials that
// anyone who reads it has.
import { useRead } from "../../api/client";
import type { Ops, RepoView } from "../../api/ops.gen";
import { rich, t } from "../../text";
import { By, FormButton, Loaded, Notice, Row, Rows, StatusMark, TextField, Time } from "../../ui";
import { RepoPage, short } from "./parts";
import { Reports } from "./Reports";
import { Vulnerabilities } from "./Vulnerabilities";
import { Advisories } from "./Advisories";
import * as links from "./links";

type Found = Ops["code.secrets"]["output"]["items"][number];

function Allow(p: { repo: RepoView; secret?: string }) {
  return (
    <FormButton op="code.allow_secret" label={p.secret ? t("Allow") : t("Allow what was refused")} submit={t("Allow credential")} input={(form) => ({ repo: p.repo.id, secret: p.secret ?? String(form.get("secret")).trim(), reason: String(form.get("reason")) })}>
      {!p.secret && <TextField name="secret" label={t("Code")} hint={t("The 16 characters from the refusal. When it names several, one code stands for all of them.")} required mono autoFocus />}
      <TextField name="reason" label={t("Why it does no harm")} hint={t("Such as: it was replaced, or it opens only an example. This stays on record.")} required rows={2} autoFocus={Boolean(p.secret)} />
    </FormButton>
  );
}

function OneSecret(p: { repo: RepoView; x: Found }) {
  const { repo, x } = p;
  const { path, commit } = x.from;
  const line = x.seen ? `#L${x.seen.line}` : "";
  const what = x.seen?.kind ?? t("Allowed before it was pushed");
  return (
    <Row
      title={what[0]?.toUpperCase() + what.slice(1)}
      to={commit ? (path ? links.files(repo.name, path, commit) + line : links.commit(repo.name, commit)) : ""}
      meta={
        <>
          {path && <span className="mono">{path}</span>} {commit && <span className="mono">{short(commit)}</span>} {x.allowed ? <bdi>{x.allowed.reason}</bdi> : <Time at={x.at} />}
        </>
      }
      status={x.allowed ? <StatusMark mark="done">{rich("Allowed by {name}", { name: <By of={x.allowed.by} /> })}</StatusMark> : <StatusMark mark="warn" tone="bad">{t("Replace it")}</StatusMark>}
      {...(repo.access === "manage" && !x.allowed ? { actions: <Allow repo={repo} secret={x.id} /> } : {})}
    />
  );
}

export function Security(p: { repo: RepoView }) {
  const { repo } = p;
  const writes = repo.access === "write" || repo.access === "manage";
  const read = useRead("code.secrets", { repo: repo.id }, writes);
  return (
    <RepoPage repo={repo} at="security">
      <div className="rules">
        <Reports repo={repo} />
        <Advisories repo={repo} />
        <Vulnerabilities repo={repo} writes={writes} />
        <section>
          <header>
            <h2>{t("Credentials")}</h2>
            {repo.access === "manage" && (
              <span className="actions">
                <Allow repo={repo} />
              </span>
            )}
          </header>
          <p className="muted">{t("Keys, tokens and passwords are kept out: a push that brings one is refused. Here are those that were in the history already, and those someone allowed.")}</p>
          {writes ? (
            <Loaded
              read={read}
              empty={(r) =>
                r.items.length === 0 && (
                  <Notice title={t("None were found")}>
                    <p>{t("All of the history was looked through. Credentials without a form of their own, such as a plain password in a setting, are not recognised.")}</p>
                  </Notice>
                )
              }
            >
              {(r) => (
                <Rows label={t("Credentials")}>
                  {r.items.map((x) => (
                    <OneSecret key={x.id} repo={repo} x={x} />
                  ))}
                </Rows>
              )}
            </Loaded>
          ) : (
            <p>{t("Only those who can write to this repository see what was found.")}</p>
          )}
        </section>
      </div>
    </RepoPage>
  );
}
