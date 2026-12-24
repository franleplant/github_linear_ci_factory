// What is said in public about a vulnerability of a repository: written on the page of its private
// report, and then readable by everyone who can read the repository (CODE-20).
import { Megaphone, Plus } from "lucide-react";
import { useState } from "react";
import { Link, useParams } from "react-router";
import { useAll, useRead } from "../../api/client";
import type { AdvisoryAffected, Ecosystem, RepoView, RepositoryAdvisoryView, SecurityReportView, Severity } from "../../api/ops.gen";
import { rich, t } from "../../text";
import { Act, By, Facts, FormButton, Loaded, ObjectPage, Row, Rows, Said, Section, SelectField, Side, StatusMark, TextField, Time, short } from "../../ui";
import { how } from "./Vulnerabilities";
import * as links from "./links";

const levels: Severity[] = ["critical", "high", "medium", "low"];
const from: Ecosystem[] = ["crates.io", "npm", "Go", "PyPI", "RubyGems", "Packagist", "NuGet", "Maven"];

/** Which versions have it, and which version does not. */
function Affected(p: { all: AdvisoryAffected[] }) {
  return (
    <ul className="plain">
      {p.all.map((a) => (
        <li key={`${a.ecosystem ?? ""} ${a.name} ${a.fixed}`}>
          {rich(a.from ? "{name}, from version {from}. Fixed in {fixed}." : "{name}, every version before the fixed one. Fixed in {fixed}.", {
            name: (
              <bdi key="n">
                <strong>{a.name}</strong>
                {a.ecosystem && ` (${a.ecosystem})`}
              </bdi>
            ),
            from: <span key="f" className="mono">{a.from}</span>,
            fixed: <strong key="x" className="mono">{a.fixed}</strong>,
          })}
        </li>
      ))}
    </ul>
  );
}
function Packages(p: { now: AdvisoryAffected[]; name: string }) {
  const [count, setCount] = useState(Math.max(1, p.now.length));
  return (
    <>
      {Array.from({ length: count }, (_, i) => {
        const now = p.now[i];
        return (
          <fieldset key={i}>
            <legend>{count > 1 ? t("What is affected, {n}", { n: i + 1 }) : t("What is affected")}</legend>
            <SelectField name={`ecosystem-${i}`} label={t("Where others get it from")} hint={t("Repositories that use the package are told.")} options={[{ value: "", name: t("It is not a package") }, ...from.map((value) => ({ value, name: value }))]} defaultValue={now?.ecosystem ?? ""} />
            <TextField name={`name-${i}`} label={t("Name")} required={i === 0} maxLength={200} defaultValue={now?.name ?? (i === 0 ? p.name : "")} />
            <TextField name={`from-${i}`} label={t("First version with it")} hint={t("Leave this empty if every version before the fixed one has it.")} mono maxLength={100} defaultValue={now?.from ?? ""} />
            <TextField name={`fixed-${i}`} label={t("Version that fixes it")} mono required={i === 0} maxLength={100} defaultValue={now?.fixed ?? ""} />
          </fieldset>
        );
      })}
      <button type="button" onClick={() => setCount(count + 1)}>
        <Plus aria-hidden="true" />
        {t("Add another package")}
      </button>
    </>
  );
}
function affectedOf(form: FormData): AdvisoryAffected[] {
  const text = (name: string, i: number): string => String(form.get(`${name}-${i}`) ?? "").trim();
  const all: AdvisoryAffected[] = [];
  for (let i = 0; form.has(`name-${i}`); i++) {
    if (text("name", i)) all.push({ ecosystem: (text("ecosystem", i) || null) as Ecosystem | null, name: text("name", i), from: text("from", i) || null, fixed: text("fixed", i) });
  }
  return all;
}

/** On the page of a private report: what will be said, and when. */
export function Advisory(p: { report: SecurityReportView }) {
  const { report } = p;
  const { draft, fixed = [] } = report;
  const published = useRead("security.advisory", { advisory: report.advisory ?? "" }, Boolean(report.advisory)).data;
  const now = draft ?? published;
  if (!now && (!report.can_fix || report.closed)) return null;
  return (
    <Section
      title={t("Advisory")}
      actions={
        report.can_fix &&
        !report.closed && (
          <FormButton
            op="security.write_advisory"
            label={now ? t("Change advisory") : t("Write advisory")}
            submit={t("Save advisory")}
            editing={`vulnerability:${report.id}`}
            input={(form) => ({ report: report.id, title: String(form.get("title")), details: String(form.get("details")), severity: String(form.get("severity")) as Severity, affected: affectedOf(form) })}
          >
            <TextField name="title" label={t("What is wrong")} required maxLength={200} defaultValue={now?.title ?? report.title} />
            <TextField name="details" label={t("What someone could do with it, and what to do until then")} hint={t("Everyone who can read the repository reads this. The report itself stays private.")} required rows={6} defaultValue={now?.details ?? ""} />
            <SelectField name="severity" label={t("How bad it is")} choose={!now && !report.severity} options={levels.map((value) => ({ value, name: how[value][0] }))} {...((now?.severity ?? report.severity) ? { defaultValue: now?.severity ?? report.severity ?? "" } : {})} />
            <Packages now={now?.affected ?? []} name={report.repo_name} />
          </FormButton>
        )
      }
    >
      {published && (
        <p>
          {rich("Published {when}: {advisory}", {
            when: <Time key="t" at={published.changed_at ?? published.at} />,
            advisory: (
              <Link key="a" to={links.advisory(published.id)}>
                <bdi>{published.title}</bdi>
              </Link>
            ),
          })}
        </p>
      )}
      {!now && <p className="muted">{t("It tells everyone who uses this what is affected, how bad it is, and which version fixes it. Write it now, and it can be published in the moment in which the fix merges.")}</p>}
      {draft && (
        <>
          <p>
            <strong>
              <bdi>{draft.title}</bdi>
            </strong>{" "}
<State advisory={draft} />
          </p>
          <Affected all={draft.affected} />
          <Said text={draft.details} />
          <p className="muted">
            {draft.agreed
              ? rich("{who} agreed that this is published in the moment in which the fix merges into the default branch.", { who: <By key="w" of={draft.agreed} /> })
              : published
                ? t("This correction is not public yet.")
                : t("Only those who see this report can read it so far.")}
          </p>
          <div className="actions">
            {draft.agreed && report.can_fix && <Act op="security.hold_advisory" input={{ report: report.id }} label={t("Do not publish it by itself")} />}
            {!draft.agreed && report.can_manage && (
              <>
                {report.fix && !fixed.length && <Act op="security.publish_advisory" input={{ report: report.id, version: draft.version, with_fix: true }} label={t("Publish with the fix")} icon={Megaphone} primary asks={t("Everyone who can read this repository reads it as soon as the fix merges, and repositories that use the package are told.")} />}
                <Act op="security.publish_advisory" input={{ report: report.id, version: draft.version }} label={t("Publish now")} icon={Megaphone} primary={fixed.length > 0} asks={fixed.length ? t("Everyone who can read this repository can read it from now on, and repositories that use the package are told.") : t("No fix was merged here yet. Everyone who can read this repository learns of the vulnerability now.")} />
              </>
            )}
          </div>
        </>
      )}
    </Section>
  );
}

function State(p: { advisory: Pick<RepositoryAdvisoryView, "severity" | "withdrawn"> }) {
  if (p.advisory.withdrawn) return <StatusMark mark="crossed">{t("Withdrawn")}</StatusMark>;
  const [word, tone] = how[p.advisory.severity];
  return <StatusMark mark="warn" {...(tone ? { tone } : {})}>{word}</StatusMark>;
}

/** On the Security page of a repository. Nothing at all while there are none. */
export function Advisories(p: { repo: RepoView }) {
  const all = useAll("security.advisories", { repo: p.repo.id }).data?.items ?? [];
  if (!all.length) return null;
  return (
    <Section title={t("Advisories")}>
      <p className="muted">{t("What was wrong here, and which version fixes it.")}</p>
      <Rows label={t("Advisories")}>
        {all.map((a) => (
          <Row
            key={a.id}
            title={a.title}
            to={links.advisory(a.id)}
            status={<State advisory={a} />}
            meta={rich("Fixed in {versions}, published {when}", { versions: <bdi key="v" className="mono">{a.affected.map((x) => `${x.name} ${x.fixed}`).join(", ")}</bdi>, when: <Time key="t" at={a.at} /> })}
          />
        ))}
      </Rows>
    </Section>
  );
}

function One(p: { advisory: RepositoryAdvisoryView }) {
  const { advisory: a } = p;
  const manages = useRead("code.repository", { repo: a.repo }).data?.access === "manage";
  return (
    <ObjectPage
      subject={`advisory:${a.id}`}
      title={a.title}
      crumbs={[
        { name: t("Code"), to: "/code" },
        { name: a.repo_name, to: links.home(a.repo_name) },
        { name: t("Security"), to: links.security(a.repo_name) },
      ]}
      status={<State advisory={a} />}
      facts={rich("Published by {who} {when}", { who: <By key="w" of={a.by} />, when: <Time key="t" at={a.at} /> })}
      actions={
        manages &&
        !a.withdrawn && (
          <FormButton op="security.withdraw_advisory" label={t("Withdraw")} submit={t("Withdraw advisory")} lasting={t("It stays readable, with your reason. Nobody is told to change anything because of it any more.")} input={(form) => ({ advisory: a.id, reason: String(form.get("reason")) })}>
            <TextField name="reason" label={t("Why it was a mistake")} required rows={3} autoFocus />
          </FormButton>
        )
      }
      side={
        <Side title={t("Details")}>
          <Facts
            facts={[
              [t("How bad it is"), how[a.severity][0]],
              ...(a.credit ? [[t("Thanks to"), <bdi key="c">{a.credit}</bdi>] as [string, React.ReactNode]] : []),
              ...(a.commits.length
                ? [
                    [
                      t("Fixed by"),
                      <span key="f">
                        {a.commits.map((c) => (
                          <Link key={c} className="mono" to={links.commit(a.repo_name, c)}>
                            {short(c)}{" "}
                          </Link>
                        ))}
                      </span>,
                    ] as [string, React.ReactNode],
                  ]
                : []),
              ...(a.changed_at ? [[t("Corrected"), <Time key="t" at={a.changed_at} />] as [string, React.ReactNode]] : []),
              ...(a.report ? [[t("Private report"), <Link key="r" to={links.report(a.report)}>{t("Open")}</Link>] as [string, React.ReactNode]] : []),
            ]}
          />
        </Side>
      }
    >
      {a.withdrawn && (
        <p className="report-closed">
          {rich("Withdrawn by {who} {when}: {reason}", { who: <By key="w" of={a.withdrawn.by} />, when: <Time key="t" at={a.withdrawn.at} />, reason: <bdi key="r">{a.withdrawn.reason}</bdi> })}
        </p>
      )}
      <Section title={t("What is affected")}>
        <Affected all={a.affected} />
      </Section>
      <Said text={a.details} />
    </ObjectPage>
  );
}
export function AdvisoryPage() {
  const { advisory = "" } = useParams();
  return <Loaded read={useRead("security.advisory", { advisory })}>{(a) => <One advisory={a} />}</Loaded>;
}
