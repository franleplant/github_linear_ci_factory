// Published vulnerabilities in the packages a repository uses.
import { Link } from "react-router";
import { useRead } from "../../api/client";
import type { RepoView, Severity, Stand, Vulnerability } from "../../api/ops.gen";
import { rich, t } from "../../text";
import { Act, By, FormButton, Loaded, Notice, Row, Rows, StatusMark, TextField, Time, type Tone } from "../../ui";
import * as links from "./links";

export const how: Record<Severity, [string, Tone | undefined]> = {
  critical: [t("Critical"), "bad"],
  high: [t("High"), "bad"],
  medium: [t("Medium"), "wait"],
  low: [t("Low"), undefined],
  unknown: [t("Severity not known"), "wait"],
  notice: [t("Notice"), undefined],
};

function State(p: { x: Vulnerability }) {
  const { x } = p;
  const [word, tone] = how[x.severity];
  if (x.gone_at != null) return <StatusMark mark="done" tone="good">{rich("Gone {when}", { when: <Time key="when" at={x.gone_at} /> })}</StatusMark>;
  if (x.dismissed) return <StatusMark mark="done">{rich("Dismissed by {name}", { name: <By of={x.dismissed.by} /> })}</StatusMark>;
  return <StatusMark mark="warn" {...(tone ? { tone } : {})}>{word}</StatusMark>;
}

function One(p: { repo: RepoView; x: Vulnerability }) {
  const { repo, x } = p;
  const first = x.names.find((n) => x.id.startsWith(n)) ?? x.names[0] ?? "";
  const input = { repo: repo.id, vulnerability: x.id };
  return (
    <Row
      title={x.package}
      status={<State x={x} />}
      meta={
        <span className="vulnerability">
          <bdi>{x.summary}</bdi>
          {x.uses.map((u) => (
            <span key={u.version}>
              {u.fixed_in
                ? rich("Version {old} is used in {file}. Fixed in {new}.", {
                    old: <span key="o" className="mono">{u.version}</span>,
                    file: <Link key="f" className="mono" to={links.files(repo.name, u.files[0] ?? "")}>{u.files.join(", ")}</Link>,
                    new: <strong key="n" className="mono">{u.fixed_in}</strong>,
                  })
                : rich("Version {old} is used in {file}. No fixed version is known.", {
                    old: <span key="o" className="mono">{u.version}</span>,
                    file: <Link key="f" className="mono" to={links.files(repo.name, u.files[0] ?? "")}>{u.files.join(", ")}</Link>,
                  })}
            </span>
          ))}
          {x.dismissed && x.gone_at == null && <span>{rich("Why it does no harm: {reason}", { reason: <bdi key="r">{x.dismissed.reason}</bdi> })}</span>}
          {x.advisory ? (
            <Link to={links.advisory(x.advisory)}>{t("Read the advisory")}</Link>
          ) : first.startsWith("ADV-") ? null : (
          <a className="mono" href={`https://osv.dev/vulnerability/${encodeURIComponent(first)}`} target="_blank" rel="noreferrer">
            {first}
          </a>
          )}
        </span>
      }
      {...(repo.state === "active" && x.gone_at == null
        ? {
            actions: x.dismissed ? (
              <Act op="code.undismiss_vulnerability" input={input} label={t("Take back")} />
            ) : (
              <FormButton op="code.dismiss_vulnerability" label={t("Dismiss")} submit={t("Dismiss vulnerability")} input={(form) => ({ ...input, reason: String(form.get("reason")) })}>
                <TextField name="reason" label={t("Why it does no harm here")} hint={t("Such as: the part with the problem is never used. This stays on record, also when the version changes.")} required rows={2} autoFocus />
              </FormButton>
            ),
          }
        : {})}
    />
  );
}

/** How far what is published is known. */
function Stands(p: { stands: Stand[] }) {
  return (
    <ul className="plain stands">
      {p.stands.map((s) => (
        <li key={s.ecosystem} className={s.problem ? "" : "muted"}>
          {s.at != null ? rich("{place}: everything published until {when}", { place: s.ecosystem, when: <Time key="when" at={s.at} /> }) : s.problem ? s.ecosystem : t("{place}: being fetched for the first time", { place: s.ecosystem })}
          {s.problem && (
            <>
              . <span role="status">{s.problem}</span>
            </>
          )}
        </li>
      ))}
    </ul>
  );
}

export function Vulnerabilities(p: { repo: RepoView; writes: boolean }) {
  const { repo, writes } = p;
  const read = useRead("code.vulnerabilities", { repo: repo.id }, writes);
  return (
    <section>
      <header>
        <h2>{t("Known vulnerabilities")}</h2>
      </header>
      <p className="muted">{rich("In the {packages} that the default branch uses. Compared again every hour with what was published since.", { packages: <Link key="p" to={`${links.home(repo.name)}/dependencies`}>{t("packages")}</Link> })}</p>
      {writes ? (
        <Loaded
          read={read}
          empty={(r) =>
            !r.has_packages && (
              <Notice title={r.checking ? t("Reading the files") : t("No packages are named here")}>
                <p>{r.checking ? t("What is known about the packages is shown here in a moment.") : t("Add the lock file of your package manager to the default branch, and its packages are watched from then on.")}</p>
              </Notice>
            )
          }
        >
          {(r) => (
            <>
              {r.checking && <p role="status">{t("Something changed. The list follows in a moment.")}</p>}
              {r.items.length > 0 ? (
                <Rows label={t("Known vulnerabilities")}>
                  {r.items.map((x) => (
                    <One key={x.id} repo={repo} x={x} />
                  ))}
                </Rows>
              ) : (
                !r.checking && r.stands.every((s) => s.at != null) && <StatusMark mark="done" tone="good">{t("None is known in the versions used here")}</StatusMark>
              )}
              <Stands stands={r.stands} />
            </>
          )}
        </Loaded>
      ) : (
        <p>{t("Only those who can write to this repository see what was found.")}</p>
      )}
    </section>
  );
}
