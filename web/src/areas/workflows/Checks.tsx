// Every check on one exact version, ours and those that other services report (CI-19).
import { ExternalLink } from "lucide-react";
import { Link, useParams } from "react-router";
import { useRead } from "../../api/client";
import type { Check } from "../../api/ops.gen";
import { list, plural, t } from "../../text";
import { Loaded, Notice, Page, Row, Rows, Tag, Time, Who } from "../../ui";
import { Commit, PlaceName } from "./common";
import { CheckMark } from "./marks";

function meta(c: Check) {
  const last = c.results.at(-1);
  return (
    <span className="run-meta">
      {c.reported_by && (
        <>
          <Tag>{t("Reported")}</Tag>
          <Who id={c.reported_by} />
        </>
      )}
      {c.results.length > 1 && <span>{plural(c.results.length, { one: "{n} result", other: "{n} results" })}</span>}
      {last && <Time at={last.at} />}
      {c.link && (
        <a href={c.link} target="_blank" rel="noreferrer nofollow">
          <ExternalLink aria-hidden="true" />
          {t("Read more there")}
        </a>
      )}
    </span>
  );
}

/** Checks that ran here and that no rule of the repository asks for. After the first that passes, this is what people want next. */
function Unasked(p: { repo: string; checks: Check[] }) {
  const repo = useRead("code.repository", { repo: p.repo }).data;
  const manages = repo?.access === "manage";
  const rules = useRead("code.rules", { repo: p.repo }, manages).data?.rules;
  const asked = new Set(rules?.flatMap((r) => r.checks ?? []));
  const names = p.checks.filter((c) => !c.reported_by && !asked.has(c.name)).map((c) => c.name);
  if (!repo || !manages || !rules || names.length === 0) return null;
  return (
    <p className="muted">
      {t("No rule asks for {checks}, so changes can merge without.", { checks: list(names) })}{" "}
      <Link className="finger" to={`/code/${encodeURIComponent(repo.name)}/rules?${new URLSearchParams(names.map((c) => ["check", c]))}`}>
        {t("Make it a rule")}
      </Link>
    </p>
  );
}

export function VersionChecks() {
  const { repo = "", commit = "" } = useParams();
  const read = useRead("checks.list", { repo, commit });
  return (
    <Page title={t("Checks")} crumbs={[{ name: t("Workflows"), to: `/workflows/runs?in=repo:${repo}` }]}>
      <p className="muted">
        <PlaceName scope={`repo:${repo}`} /> <Commit id={commit} />
      </p>
      <Loaded
        read={read}
        empty={(r) =>
          r.checks.length === 0 && (
            <Notice title={t("Nothing has checked this version")}>
              <p>{t("A step of a workflow is a check if it has a name for it. Other services can report theirs.")}</p>
            </Notice>
          )
        }
      >
        {(r) => (
          <>
            <Rows label={t("Checks")}>
              {r.checks.map((c) => (
                <Row key={`${c.name} ${c.reported_by}`} {...(c.run ? { to: `/workflows/run/${c.run}` } : {})} title={c.name} lead={<span className="workflows-lead"><CheckMark state={c.state} /></span>} meta={meta(c)} />
              ))}
            </Rows>
            <Unasked repo={repo} checks={r.checks} />
            {r.checks.some((c) => c.reported_by) && (
              <p className="muted small">{t("What is reported did not run here. It decides about a branch only if the rules of that branch name the check and who reports it.")}</p>
            )}
          </>
        )}
      </Loaded>
    </Page>
  );
}
