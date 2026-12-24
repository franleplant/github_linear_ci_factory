// Vulnerabilities reported in private: the list on the Security page of a repository, and the page
// of one report (CODE-20). Only those who may see a report get anything of it from the server.
import { LockKeyhole, ShieldAlert } from "lucide-react";
import { Link, useParams } from "react-router";
import { useAll, useRead } from "../../api/client";
import type { RepoView, SecurityReportView, Severity } from "../../api/ops.gen";
import { rich, t } from "../../text";
import { Act, By, Facts, FormButton, Loaded, ObjectPage, Picker, Row, Rows, Said, Section, SelectField, Side, StatusMark, TextField, Time, Who, subjectFrom, useSubjects } from "../../ui";
import { Advisory } from "./Advisories";
import { how } from "./Vulnerabilities";
import * as links from "./links";

const levels: Severity[] = ["critical", "high", "medium", "low"];
/** Nobody has to know how bad it is to report it. */
function Badness(p: { now?: Severity | null | undefined }) {
  const all = [...(p.now ? [] : [{ value: "", name: t("I do not know") }]), ...levels.map((value) => ({ value, name: how[value][0] }))];
  return <SelectField name="severity" label={t("How bad it is")} options={all} {...(p.now ? { defaultValue: p.now } : {})} />;
}
const severityOf = (form: FormData) => ({ severity: (String(form.get("severity")) || null) as Severity | null });

function State(p: { report: SecurityReportView }) {
  const { closed, fixed = [], severity } = p.report;
  if (fixed.length) return <StatusMark mark="done" tone="good">{t("Fixed")}</StatusMark>;
  if (closed) return <StatusMark mark="crossed">{t("Closed")}</StatusMark>;
  const [word, tone] = severity ? how[severity] : [t("Open"), "wait" as const];
  return <StatusMark mark="warn" {...(tone ? { tone } : {})}>{word}</StatusMark>;
}

export function Reports(p: { repo: RepoView }) {
  const { repo } = p;
  const me = useRead("access.me", {}, true);
  const open = useAll("security.reports", { repo: repo.id });
  const closed = useAll("security.reports", { repo: repo.id, closed: true });
  const all = [...(open.data?.items ?? []), ...(closed.data?.items ?? [])];
  return (
    <Section
      title={t("Private reports")}
      actions={
        me.data && (
          <FormButton op="security.report" icon={<ShieldAlert aria-hidden="true" />} submit={t("Send in private")} input={(form) => ({ repo: repo.id, title: String(form.get("title")), description: String(form.get("description")), ...severityOf(form) })}>
            <p className="muted">{t("Only those who manage this repository read it, and whoever they ask to help. They answer you on the page of the report.")}</p>
            <TextField name="title" label={t("What is wrong")} hint={t("Such as: anyone can read another customer's orders")} required autoFocus maxLength={200} />
            <TextField name="description" label={t("How to see it, and what someone could do with it")} required rows={7} />
            <Badness />
          </FormButton>
        )
      }
    >
      <p className="muted">{me.data ? t("If you found a way to do harm here, tell those who can fix it, and nobody else. You see your own reports, and those who manage this repository see all of them.") : t("If you found a way to do harm here, sign in to tell those who can fix it, and nobody else.")}</p>
      {all.length > 0 && (
        <Rows label={t("Private reports")}>
          {all.map((r) => (
            <Row key={r.id} title={r.title} to={links.report(r.id)} status={<State report={r} />} meta={rich("Reported by {who} {when}", { who: <By key="w" of={r.by} />, when: <Time key="t" at={r.at} /> })} />
          ))}
        </Rows>
      )}
    </Section>
  );
}

/** Who else can see it, and a way to let someone in. */
function People(p: { report: SecurityReportView }) {
  const { report } = p;
  const subjects = useSubjects({ teams: false });
  return (
    <Side title={t("Who can see this")}>
      <ul className="plain">
        <li>
          {rich("{who}, who reported it", { who: <By key="w" of={report.by} /> })}
        </li>
        <li>{rich("Everyone who manages {repository}", { repository: <bdi key="r">{report.repo_name}</bdi> })}</li>
        {report.people.map((m) => (
          <li key={m} className="let-in">
            <Who id={m} />
            {report.can_manage && <Act op="security.let_in" input={{ report: report.id, member: m, remove: true }} label={t("Take out")} />}
          </li>
        ))}
      </ul>
      {report.can_manage && (
        <FormButton
          op="security.let_in"
          submit={t("Let in")}
          input={(form) => {
            const who = subjectFrom(String(form.get("member")));
            return { report: report.id, member: "member" in who ? who.member : "" };
          }}
        >
          <Picker name="member" label={t("Who can help")} options={subjects} required />
        </FormButton>
      )}
    </Side>
  );
}

/** Where it is fixed. Everything about that is on the pages of the private copy. */
function Fix(p: { report: SecurityReportView }) {
  const { report } = p;
  const { fix_name: name, fixed = [] } = report;
  const pulls = useAll("pulls.list", { repo: report.fix ?? "" }, Boolean(report.fix && name));
  if (!name && !fixed.length && (report.closed || !report.can_fix)) return null;
  const all = pulls.data?.items ?? [];
  const start = (
    <Act op="security.start_fix" input={{ report: report.id }} icon={LockKeyhole} primary={!report.fix} />
  );
  return (
    <Section title={t("Fix")} actions={!report.fix && report.can_fix && !report.closed && start}>
      {fixed.map((f) => (
        <p key={f.branch}>
          {rich("Merged into {branch} as {commit} {when}. Everyone who can read {repository} can read it.", {
            branch: <bdi key="b" className="mono">{f.branch}</bdi>,
            commit: (
              <Link key="c" className="mono" to={links.commit(report.repo_name, f.commit)}>
                {f.commit.slice(0, 8)}
              </Link>
            ),
            when: <Time key="t" at={f.at} />,
            repository: <bdi key="r">{report.repo_name}</bdi>,
          })}
        </p>
      ))}
      {!report.fix && <p className="muted">{t("A fix is made in a private copy of the repository. Its branches, pull requests and checks are seen only by those who see this report.")}</p>}
      {name && !fixed.length && (
        <p className="muted">
          {rich("Made in {copy}, which only those who see this report can see. The same rules hold there. It becomes visible to everyone who can read {repository} once it merges.", {
            copy: (
              <Link key="c" to={links.home(name)}>
                <bdi>{name}</bdi>
              </Link>
            ),
            repository: <bdi key="r">{report.repo_name}</bdi>,
          })}
        </p>
      )}
      {name && all.length > 0 && (
        <Rows label={t("Pull requests for the fix")}>
          {all.map((x) => (
            <Row key={x.pull.id} title={x.pull.title} to={`/pulls/${x.pull.id}`} meta={<By of={x.pull.author} />} />
          ))}
        </Rows>
      )}
      {name && !all.length && !fixed.length && pulls.data && report.can_fix && (
        <p>
          {rich("Push a branch there, or edit a file, and {open}.", {
            open: (
              <Link key="o" to={`/pulls/new?${new URLSearchParams({ repo: name })}`}>
                {t("open a pull request")}
              </Link>
            ),
          })}
        </p>
      )}
    </Section>
  );
}

function Thanks(p: { report: SecurityReportView }) {
  const { report } = p;
  return (
    <Side title={t("Thanks")}>
      <p>{report.credit ? rich("The advisory will thank {name}.", { name: <bdi key="n">{report.credit}</bdi> }) : report.yours ? t("The advisory will not name you, unless you want it to.") : t("Whoever reported this has not asked to be named.")}</p>
      {report.yours && (
        <FormButton op="security.set_credit" editing={`vulnerability:${report.id}`} label={report.credit ? t("Change the name") : t("Be named")} submit={t("Save name")} input={(form) => ({ report: report.id, name: String(form.get("name")) })}>
          <TextField name="name" label={t("Your name in the advisory")} hint={t("Everyone can read an advisory. Leave this empty to stay unnamed.")} defaultValue={report.credit ?? ""} maxLength={100} autoFocus />
        </FormButton>
      )}
    </Side>
  );
}

function One(p: { report: SecurityReportView }) {
  const { report } = p;
  const mine = report.yours || report.can_manage;
  return (
    <ObjectPage
      subject={`vulnerability:${report.id}`}
      title={report.title}
      crumbs={[
        { name: t("Code"), to: "/code" },
        { name: report.repo_name, to: links.home(report.repo_name) },
        { name: t("Security"), to: links.security(report.repo_name) },
      ]}
      status={<State report={report} />}
      facts={rich("Reported by {who} {when}", { who: <By key="w" of={report.by} />, when: <Time key="t" at={report.at} /> })}
      actions={
        mine && (
          <>
            <FormButton op="security.edit_report" editing={`vulnerability:${report.id}`} label={t("Edit")} submit={t("Save report")} input={(form) => ({ report: report.id, title: String(form.get("title")), description: String(form.get("description")), ...severityOf(form) })}>
              <TextField name="title" label={t("What is wrong")} required maxLength={200} defaultValue={report.title} />
              <TextField name="description" label={t("How to see it, and what someone could do with it")} required rows={7} defaultValue={report.description} />
              <Badness now={report.severity} />
            </FormButton>
            {report.can_manage && !report.fixed?.length &&
              (report.closed ? (
                <Act op="security.reopen_report" input={{ report: report.id }} label={t("Open again")} />
              ) : (
                <FormButton op="security.close_report" label={t("Close")} submit={t("Close report")} input={(form) => ({ report: report.id, reason: String(form.get("reason")) })}>
                  <TextField name="reason" label={t("Why nothing has to be fixed")} hint={t("Whoever reported it reads this.")} required rows={3} autoFocus />
                </FormButton>
              ))}
          </>
        )
      }
      side={
        // The mark beside the title says how bad an open report is.
        <>
          <People report={report} />
          <Thanks report={report} />
          {(report.closed || !report.severity) && (
            <Side title={t("Details")}>
              <Facts facts={[[t("How bad it is"), report.severity ? how[report.severity][0] : t("Not said yet")]]} />
            </Side>
          )}
        </>
      }
    >
      {report.closed && (
        <p className="report-closed">
          {rich("Closed by {who} {when}: {reason}", { who: <By key="w" of={report.closed.by} />, when: <Time key="t" at={report.closed.at} />, reason: <bdi key="r">{report.closed.reason}</bdi> })}
        </p>
      )}
      <Said text={report.description} />
      <Fix report={report} />
      <Advisory report={report} />
    </ObjectPage>
  );
}
export function ReportPage() {
  const { report = "" } = useParams();
  return <Loaded read={useRead("security.get", { report })}>{(r) => <One report={r} />}</Loaded>;
}
