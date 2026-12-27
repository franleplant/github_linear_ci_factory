import { Ellipsis, FolderGit2, GitPullRequest } from "lucide-react";
import { useState } from "react";
import { Link, Navigate, Route, Routes, useLocation, useNavigate, useParams } from "react-router";
import { fileUrl, useAll, useRead } from "../../api/client";
import type { ClaimPoint, ClaimStanding, EvidenceBatch, Ops, RepositoryEvidence } from "../../api/ops.gen";
import { plural, rich, t } from "../../text";
import { Act, By, CheckField, Facts, Form, FormButton, Loaded, More, Notice, ObjectPage, Page, Picker, Reference, Row, Rows, Section, Side, StatusMark, Tabs, Tag, TextField, Time, type Crumb, toast, useMembers, Who } from "../../ui";
import { BatchRow, BatchStatus } from "./Batch";
import { Custom } from "./Custom";
import { Claim, From } from "./Claim";
import { Snippet } from "./lines";
import { Measure } from "./Measures";
import { Bounds, Ended, Failure, ResultLine, Statement, checkNames, resultRow } from "./Result";
import { Scene, alone } from "./Scenes";
import { Headline, Strength, Weight } from "./strength";
import { EvidenceView } from "./View";
import { kinds, strengths, summary } from "./words";
import "./evidence.css";

const home: Crumb = { name: t("Evidence"), to: "/evidence" };
const at = (repo: string): Crumb => ({ name: repo, to: `/evidence/r/${repo}` });

/** A link can name a repository by its identifier, which says nothing to people. */
const useName = (repo: string): string => useRead("code.repository", { repo }).data?.name ?? repo;

/** Whatever fails is worse than what became weaker, and a property is worse than what is only proposed. */
const urgency = (r: RepositoryEvidence): number => (r.failing ? 0 : r.to_look_at ? 1 : r.pulls_to_look_at ? 2 : 3);

/** What needs a look in any repository, and then the others (EV-23). */
function Repositories() {
  const read = useAll("evidence.overview", {});
  return (
    <Page title={t("Evidence")}>
      <Loaded
        read={read}
        empty={(v) =>
          v.items.length === 0 && (
            <Notice title={t("No repository yet")}>
              <p>{t("For each repository: what must always be true, what shows that it is, and what tools said about its code. Create a repository and push to it first.")}</p>
            </Notice>
          )
        }
      >
        {({ items }) => {
          const look = items.filter((r) => urgency(r) < 3).sort((a, b) => urgency(a) - urgency(b));
          const fine = items.filter((r) => urgency(r) === 3);
          return (
            <>
              {look.map((r) => (
                <ToLookAt key={r.repo} of={r} />
              ))}
              {fine.length > 0 && (
                <section className="grouped">
                  {look.length > 0 && (
                    <header>
                      <h2>{t("Nothing fails or was weakened")}</h2>
                    </header>
                  )}
                  <Rows label={t("Repositories")}>
                    {fine.map((r) => (
                      <Row key={r.repo} to={`/evidence/r/${r.name}`} title={r.name} lead={<FolderGit2 aria-hidden="true" />} meta={<Silent of={r} />} status={<Held of={r} />} />
                    ))}
                  </Rows>
                </section>
              )}
            </>
          );
        }}
      </Loaded>
    </Page>
  );
}

/** How much of what a repository says always holds is supported. */
function held({ properties: all, supported }: RepositoryEvidence): string {
  if (supported === 0) return plural(all, { one: "Its claim is not supported", other: "None of {n} claims supported" });
  return all === supported ? plural(all, { one: "{n} claim supported", other: "All {n} claims supported" }) : t("{n} of {all} claims supported", { n: supported, all });
}
/** What merged without saying what should hold. Nothing fails there, because nothing is said. */
function Silent(p: { of: RepositoryEvidence }) {
  const { merged, silent } = p.of;
  if (silent === 0) return null;
  return <Tag tone="wait">{silent === merged ? plural(merged, { one: "The one change merged lately makes no claims", other: "All {n} changes merged lately make no claims" }) : t("{n} of {all} changes merged lately make no claims", { n: silent, all: merged })}</Tag>;
}
function Held(p: { of: RepositoryEvidence }) {
  const r = p.of;
  if (r.properties > 0 && r.properties === r.supported) return <StatusMark mark="done" tone="good">{held(r)}</StatusMark>;
  return r.properties > 0 ? <StatusMark mark="half" tone="wait">{held(r)}</StatusMark> : null;
}

/** What fails, became weaker or is no longer checked in one repository, and which open changes would do that. */
function ToLookAt(p: { of: RepositoryEvidence }) {
  const r = p.of;
  const more = r.to_look_at - r.look_at.length;
  const morePulls = r.pulls_to_look_at - r.pulls.length;
  return (
    <section className="grouped">
      <header>
        <h2>
          <Link to={`/evidence/r/${r.name}`}>
            <bdi>{r.name}</bdi>
          </Link>
        </h2>
        {r.properties > 0 && <span className="muted">{held(r)}</span>}
        <Silent of={r} />
      </header>
      <Rows label={t("To look at in {name}", { name: r.name })}>
        {r.look_at.map((x) => (
          <Row key={x.claim} to={`/evidence/c/${x.claim}`} title={x.text} lead={<Weight strength={x.standing.strength} failing={x.standing.failing} />} status={<Worse of={x} />} />
        ))}
        {more > 0 && <Row to={`/evidence/r/${r.name}`} title={plural(more, { one: "{n} more claim", other: "{n} more claims" })} lead={<Ellipsis aria-hidden="true" />} />}
        {r.pulls.map((x) => (
          <Row
            key={x.on}
            to={`/evidence/pull/${x.on.slice("pull:".length)}`}
            title={x.title}
            lead={<GitPullRequest aria-label={t("Pull request")} />}
            status={
              <>
                {x.position.failing > 0 && <StatusMark mark="failed" tone="bad">{plural(x.position.failing, { one: "{n} claim fails", other: "{n} claims fail" })}</StatusMark>}
                {x.position.weakened > 0 && <Tag tone="wait">{plural(x.position.weakened, { one: "{n} check weakened", other: "{n} checks weakened" })}</Tag>}
              </>
            }
          />
        ))}
        {morePulls > 0 && <Row to={`/evidence/r/${r.name}/compare`} title={plural(morePulls, { one: "{n} more pull request", other: "{n} more pull requests" })} lead={<Ellipsis aria-hidden="true" />} />}
      </Rows>
    </section>
  );
}

/** Why a property needs a look, in words. */
function Worse(p: { of: { standing: ClaimStanding; weaker: boolean; stopped: boolean } }) {
  const x = p.of;
  return (
    <>
      {x.standing.failing && <StatusMark mark="failed" tone="bad">{t("Failing")}</StatusMark>}
      {x.weaker && <Tag tone="wait">{t("Weaker than before")}</Tag>}
      {x.stopped && <Tag tone="wait">{t("No longer checked")}</Tag>}
    </>
  );
}

function NotHere() {
  return (
    <Page title={t("Evidence")}>
      <Notice title={t("Not here")}>
        <p>{t("There is no page of evidence at this address.")}</p>
        <Link className="button" to="/evidence">
          {t("Show all repositories")}
        </Link>
      </Notice>
    </Page>
  );
}

function RepoTabs(p: { repo: string }) {
  const { pathname } = useLocation();
  const base = `/evidence/r/${p.repo}`;
  const tabs = [
    { to: base, name: t("Always true") },
    { to: `${base}/results`, name: t("Results") },
    { to: `${base}/compare`, name: t("Changes") },
    { to: `${base}/settings`, name: t("Settings") },
  ];
  return <Tabs label={t("Evidence of this repository")} at={pathname} tabs={tabs} />;
}

/** How a claim stood over time, newest at the end: a line of weights. */
function Trail(p: { points: ClaimPoint[] }) {
  const points = p.points.slice(0, 12).reverse();
  return (
    <span className="trail" role="img" aria-label={t("Earlier: {levels}", { levels: points.map((x) => (x.standing.failing ? t("Failing") : strengths[x.standing.strength])).join(", ") })}>
      {points.map((x) => (
        <Weight key={x.seq} strength={x.standing.strength} failing={x.standing.failing} />
      ))}
    </span>
  );
}

/** The property catalog (EV-23). */
function Properties() {
  const { repo = "" } = useParams();
  const read = useRead("evidence.properties", { repo });
  return (
    <Page
      title={useName(repo)}
      crumbs={[home]}
      tabs={<RepoTabs repo={repo} />}
      actions={
        <FormButton
          op="evidence.add_claim"
          primary
          input={(f) => {
            const paths = String(f.get("paths")).split(/[\s,]+/).filter(Boolean);
            return { repo, text: String(f.get("text")), paths };
          }}
        >
          <TextField name="text" label={t("What must always be true")} hint={t("One thing that can be true or not, in plain words.")} rows={3} required autoFocus />
          <TextField name="paths" label={t("Files it is about")} hint={t("Changes to these show the claim. Such as src/billing/**. Without any, every change does.")} mono />
        </FormButton>
      }
    >
      <Loaded
        read={read}
        empty={(v) =>
          v.properties.length + v.withdrawn.length === 0 && (
            <Notice title={t("Nothing is marked as always true")}>
              <p>{t("Write down what must stay true whatever changes, such as that a customer never pays twice. Every pull request then shows whether it still holds, and what shows it.")}</p>
            </Notice>
          )
        }
      >
        {(v) => (
          <>
            <p className="summary">{summary(v.properties)}</p>
            <div className="catalog"><Rows label={t("Always true")}>
              {v.properties.map((x) => (
                <Row
                    key={x.claim.id}
                    to={`/evidence/c/${x.claim.id}`}
                    title={x.claim.text}
                    lead={<Weight strength={x.standing.strength} failing={x.standing.failing} />}
                    meta={
                      <span className="catalog-line">
                        <span className="catalog-level" data-failing={x.standing.failing}>{x.standing.failing ? t("Failing") : strengths[x.standing.strength]}</span>
                        {x.support[0] && <span>{checkNames(x.support.map((s) => s.link.check))}</span>}
                      </span>
                    }
                    status={
                      <>
                        <Worse of={{ ...x, standing: { ...x.standing, failing: false } }} />
                        {x.state.disputed && <Tag tone="wait">{t("Disputed")}</Tag>}
                        {x.history.length > 1 && <Trail points={x.history} />}
                      </>
                    }
                  />
              ))}
            </Rows></div>
            {v.withdrawn.length > 0 && (
              <details className="fold">
                <summary>{plural(v.withdrawn.length, { one: "{n} withdrawn", other: "{n} withdrawn" })}</summary>
                <ul className="plain-list">
                  {v.withdrawn.map((w) => (
                    <li key={w.claim.id}>
                      <span dir="auto">{w.claim.text}</span> <By of={w.said.by} /> <span dir="auto">{w.said.why}</span>
                      <Act op="evidence.withdraw_claim" input={{ repo, claim: w.claim.id, undo: true, why: "" }} label={t("Count it again")} />
                    </li>
                  ))}
                </ul>
              </details>
            )}
          </>
        )}
      </Loaded>
    </Page>
  );
}

/** What someone did to a claim. */
function did(kind: string, data: unknown): string {
  const d = data as { withdrawn?: boolean; disputed?: boolean; taken_back?: boolean; holds?: boolean };
  switch (kind) {
    case "claim.added":
      return t("wrote it");
    case "claim.edited":
      return t("changed its words or files");
    case "claim.withdrawn":
      return d.withdrawn ? t("withdrew it") : t("counts it again");
    case "claim.disputed":
      return d.disputed ? t("disputed it") : t("took back the dispute");
    case "claim.not_shown":
      return d.taken_back ? t("took back that nothing shows it") : t("said that nothing shows it");
    case "claim.evidence_wanted":
      return t("asked for stronger evidence");
    case "claim.match_proposed":
      return t("linked a check");
    case "claim.match_accepted":
      return t("confirmed that a check fits it");
    case "claim.match_taken_back":
      return t("took back that a check fits it");
    case "claim.match_removed":
      return t("removed a check");
    case "claim.reviewed":
      return d.holds ? t("reviewed it: it holds") : t("reviewed it: it does not hold");
    case "claim.report_accepted":
      return t("took a report against it as true");
    default:
      return t("did something else with it");
  }
}

/** A standing claim: how it stood on the main branch, and what was done with it. */
function ClaimPage() {
  const { claim = "" } = useParams();
  const read = useRead("evidence.claim_history", { claim });
  const repo = read.data?.repo ?? "";
  const now = useRead("evidence.properties", { repo }, repo !== "");
  const main = useRead("evidence.view", { on: `repo:${repo}` }, repo !== "");
  const place = useRead("code.repository", { repo }, repo !== "");
  const property = now.data?.properties.find((x) => x.claim.id === claim);
  return (
    <Loaded read={read}>
      {(v) => (
        <ObjectPage
          subject={`claim:${claim}`}
          title={v.claim.text}
          crumbs={[home, at(place.data?.name ?? repo)]}
          status={property ? <Headline standing={property.standing} /> : v.state.withdrawn ? <StatusMark mark="crossed">{t("Withdrawn")}</StatusMark> : undefined}
          side={
            <Side title={t("About")}>
              <Facts facts={[[t("From"), <From key="f" from={v.claim.from} by={v.claim.by} />], ...("repository" in v.claim.from ? [[t("Files"), <span key="p" className="mono">{v.claim.from.repository.paths.join(" ") || t("All")}</span>] as [string, React.ReactNode]] : [])]} />
            </Side>
          }
        >
          {property && (
            <Section title={t("What shows it on the main branch")}>
              <ul className="claims evidence" data-alone>
                <Claim of={property} on={`repo:${repo}`} here={`claim:${claim}`} repo={repo} checks={main.data?.other ?? []} alone />
              </ul>
            </Section>
          )}
          <Section title={t("On the main branch, newest first")}>
            {v.points.length === 0 && <p className="muted">{t("Nothing was merged or pushed since it was written.")}</p>}
            <ol className="points">
              {v.points.map((x) => (
                <li key={x.seq}>
                  <Headline standing={x.standing} />
                  <span className="mono muted">{x.commit.slice(0, 7)}</span>
                  {x.pull && <Reference subject={x.pull} />}
                  <Time at={x.at} />
                </li>
              ))}
            </ol>
          </Section>
          <Section title={t("What people and agents did")}>
            <ul className="plain-list small">
              {/* How it stands changes by itself, and is listed above. */}
              {v.events.filter((e) => e.event.kind !== "claim.standing_changed").map((e) => (
                <li key={e.seq}>
                  <By of={e.actor} /> {did(e.event.kind, e.event.data)} <Time at={e.at} />
                </li>
              ))}
            </ul>
          </Section>
        </ObjectPage>
      )}
    </Loaded>
  );
}

/** What tools said about any version, newest first, version by version. */
function Results() {
  const { repo = "" } = useParams();
  const [pages, setPages] = useState<(string | undefined)[]>([undefined]);
  return (
    <Page title={useName(repo)} crumbs={[home]} tabs={<RepoTabs repo={repo} />}>
      {pages.map((after, i) => (
        <ResultsPart key={after ?? ""} repo={repo} after={after} last={i === pages.length - 1} onMore={(n) => setPages([...pages, n])} />
      ))}
    </Page>
  );
}
function ResultsPart(p: { repo: string; after: string | undefined; last: boolean; onMore: (next: string) => void }) {
  const read = useRead("evidence.list", { repo: p.repo, ...(p.after ? { after: p.after } : {}) });
  return (
    <Loaded
      read={read}
      empty={(v) =>
        v.batches.length === 0 && (
          <Notice title={t("No tool has said anything yet")}>
            <p>{t("What Lean, TLA+, Kani, tests, scanners, benchmarks and recordings say about the code appears here, from workflows or sent in with evidence.submit.")}</p>
          </Notice>
        )
      }
    >
      {(v) => (
        <>
          {[...new Set(v.batches.map((b) => b.commit))].map((c) => (
            <Version key={c} repo={p.repo} commit={c} said={v.batches.filter((b) => b.commit === c)} />
          ))}
          {p.last && <More next={v.next} onMore={() => v.next && p.onMore(v.next)} />}
        </>
      )}
    </Loaded>
  );
}
/** What tools said about one version, with whatever did not pass first. */
function Version(p: { repo: string; commit: string; said: EvidenceBatch[] }) {
  const bad = (b: EvidenceBatch): number => (b.failed ? 0 : b.undecided ? 1 : 2);
  const [newest] = p.said;
  // What only one tool said fits beside the name of the version.
  const more = p.said.length > 1;
  return (
    <section className="grouped evidence-version" data-only={!more}>
      <header>
        <h2>
          <Reference subject={`commit:${p.repo}/${p.commit}`} />
        </h2>
        <span className="mono muted">{p.commit.slice(0, 7)}</span>
        {newest && <span className="muted small"><Time at={newest.at} /></span>}
        {newest && !more && (
          <span className="evidence-only small">
            <Link to={`/evidence/r/${p.repo}/results/${newest.id}`}>{plural(newest.results, { one: "{n} result of {tool}", other: "{n} results of {tool}" }, { tool: newest.tool })}</Link>
            <BatchStatus of={newest} />
          </span>
        )}
      </header>
      {more && (
        <Rows label={t("Results for {commit}", { commit: p.commit.slice(0, 7) })}>
          {[...p.said].sort((a, b) => bad(a) - bad(b)).map((b) => (
            <BatchRow key={b.id} of={b} repo={p.repo} same />
          ))}
        </Rows>
      )}
    </section>
  );
}

/** Every result of one report. */
function Report() {
  const { repo = "", report = "" } = useParams();
  const [from, setFrom] = useState(0);
  const read = useRead("evidence.results", { report, from });
  return (
    <Loaded read={read}>
      {({ report: b, results, next }) => (
        <Page title={[b.tool, b.version].filter(Boolean).join(" ")} crumbs={[home, at(repo), { name: t("Results"), to: `/evidence/r/${repo}/results` }]}>
          <p className="facts">
            <span className="mono">{b.commit.slice(0, 7)}</span>
            <span className="from">{rich("reported by {who}", { who: <By of={b.by} /> })}</span>
            <Time at={b.at} />
            <span>{plural(b.results, { one: "{n} result", other: "{n} results" })}</span>
          </p>
          <Rows label={t("Results")}>
            {results.map((o) => (
              <Row key={o.id} to={resultRow(o).to} title={resultRow(o).title} lead={<Ended of={{ ended: o.ended, inconsistent: false }} />} meta={kinds[o.kind]} {...(o.ended === "passed" ? { status: <Strength strength={o.strength} /> } : {})} />
            ))}
          </Rows>
          <div className="evidence-choices">
            {from > 0 && (
              <button type="button" className="button" onClick={() => setFrom(Math.max(0, from - 100))}>
                {t("Show those before")}
              </button>
            )}
            {next != null && (
              <button type="button" className="button" onClick={() => setFrom(next)}>
                {t("Show the next ones")}
              </button>
            )}
          </div>
        </Page>
      )}
    </Loaded>
  );
}

function Compare() {
  const { repo = "" } = useParams();
  const branches = useAll("code.branches", { repo });
  const go = useNavigate();
  return (
    <Page title={useName(repo)} crumbs={[home]} tabs={<RepoTabs repo={repo} />}>
      <Loaded
        read={branches}
        empty={(v) =>
          v.items.length < 2 && (
            <Notice title={t("Only one branch")}>
              <p>{t("Push a branch, and its claims and evidence against the main branch appear here, before there is a pull request.")}</p>
            </Notice>
          )
        }
      >
        {(v) => {
          const main = v.items.find((b) => b.default)?.name ?? "main";
          const others = v.items.filter((b) => !b.default);
          return (
            <>
              <Proposed repo={repo} />
              <Picker label={t("Compare a branch with {main}", { main })} options={others.map((b) => ({ value: b.name, name: b.name }))} onPick={(b) => go(`/evidence/compare/${repo}:${main}...${b}`)} />
              <Rows label={t("Branches")}>
                {others.map((b) => (
                  <Row key={b.name} to={`/evidence/compare/${repo}:${main}...${b.name}`} title={b.name} lead={<span className="mono muted">{b.commit.slice(0, 7)}</span>} meta={<Time at={b.moved_at} />} />
                ))}
              </Rows>
            </>
          );
        }}
      </Loaded>
    </Page>
  );
}

/** The evidence for what one version has that another does not, without a pull request. */
function Comparison() {
  const { "*": range = "" } = useParams();
  const [repo = "", versions = ""] = range.split(/:(.*)/s);
  const read = useRead("code.repository", { repo });
  const [base, head] = versions.split("...");
  return (
    <Loaded read={read}>
      {(r) => {
        const subject = `compare:${r.id}:${versions}`;
        return (
          <ObjectPage subject={subject} title={head ?? versions} crumbs={[home, at(r.name)]} facts={<span className="from">{rich("compared with {base}", { base: <span className="mono">{base}</span> })}</span>}>
            <EvidenceView subject={subject} />
          </ObjectPage>
        );
      }}
    </Loaded>
  );
}

/** Links from before pull requests had a page of their own, where their evidence comes first. */
function Change() {
  const { pull = "" } = useParams();
  return <Navigate to={`/pulls/${pull}`} replace />;
}
/** What is proposed to a repository, as a way to its evidence. */
function Proposed(p: { repo: string }) {
  const read = useAll("pulls.list", { repo: p.repo });
  if (!read.data?.items.length) return null;
  return (
    <Section title={t("Pull requests")}>
      <Rows label={t("Pull requests")}>
        {read.data.items.map(({ pull: x }) => (
          <Row key={x.id} to={`/pulls/${x.id}`} title={x.title} lead={<span className="mono muted">{x.id}</span>} meta={<Time at={x.updated_at} />} />
        ))}
      </Rows>
    </Section>
  );
}

type Piece = Ops["evidence.get"]["output"];

function Again(p: { of: Piece }) {
  const { result, files } = p.of;
  const s = result.source;
  return (
    <Section title={t("Making it again")}>
      {"run" in s ? (
        <>
          <p className="muted">{t("Run this on commit {commit} anywhere, or run it again here.", { commit: result.commit.slice(0, 7) })}</p>
          <Snippet text={s.run.command} label={t("The command")} />
          {s.run.environment && <p className="mono small">{s.run.environment}</p>}
          <Act op="evidence.repeat" input={{ evidence: result.id }} />
        </>
      ) : (
        <p className="muted">
          {s.reported.from ? t("This came from {place}, so it can only be made again there, on commit {commit}.", { place: s.reported.from, commit: result.commit.slice(0, 7) }) : t("This was sent in from elsewhere, so it can only be made again there, on commit {commit}.", { commit: result.commit.slice(0, 7) })}{" "}
          {s.reported.link && (
            <a href={s.reported.link} rel="noreferrer nofollow" target="_blank">
              {t("Where it was made")}
            </a>
          )}
        </p>
      )}
      {files.length > 0 && (
        <ul className="plain-list">
          {files.map((f) => (
            <li key={f.id}>
              <a className="mono" href={fileUrl(f.id)} download={f.name}>
                {f.name}
              </a>
            </li>
          ))}
        </ul>
      )}
      {result.repeats.length > 1 && (
        <ul className="plain-list" aria-label={t("Every time it ran on this version")}>
          {result.repeats.map((r) => (
            <li key={r.id}>
              <Ended of={{ ended: r.ended, inconsistent: false }} /> <Time at={r.at} /> {r.retry && <Tag>{t("Retry")}</Tag>}
            </li>
          ))}
        </ul>
      )}
    </Section>
  );
}

/** A whole report is addressed like one of its results, only without a number. */
function Whole(p: { report: string }) {
  return <Loaded read={useRead("evidence.results", { report: p.report, from: 0 })}>{({ report }) => <Navigate to={`/evidence/r/${report.repo}/results/${report.id}`} replace />}</Loaded>;
}

function Kept() {
  const { id = "" } = useParams();
  return id.includes(".") ? <One id={id} /> : <Whole report={id} />;
}

/** One result, with everything known about it. */
function One({ id }: { id: string }) {
  const read = useRead("evidence.get", { evidence: id });
  return (
    <Loaded read={read}>
      {(v) => {
        const r = v.result;
        const scene = alone(r);
        return (
          <ObjectPage
            subject={`evidence:${id}`}
            title={r.name}
            crumbs={[home, { name: t("Results"), to: `/evidence/r/${v.repo}/results` }]}
            status={<ResultLine of={r} strength />}
            side={
              <Side title={t("About")}>
                <Facts
                  facts={[
                    [t("Commit"), <span key="c" className="mono">{r.commit.slice(0, 12)}</span>],
                    [t("Tool"), <bdi key="v">{[r.tool, r.version].filter(Boolean).join(" ")}</bdi>],
                    [t("From"), <By key="w" of={r.by} />],
                    [t("When"), <Time key="t" at={r.at} />],
                    ...(v.kept_for ? [[t("Kept for"), <Reference key="k" subject={v.kept_for} />] as [string, React.ReactNode]] : []),
                  ]}
                />
              </Side>
            }
          >
            {scene && (
              <Section title={t("Recording")}>
                <Scene scene={scene} subject={`evidence:${id}`} bare />
              </Section>
            )}
            <Custom of={r} files={v.files} />
            {(r.ended === "failed" || (r.findings?.length ?? 0) > 0 || (r.ended === "undecided" && r.why)) && (
              <Section title={r.ended === "failed" ? t("How it fails") : t("What it found")}>
                <Failure of={r} />
              </Section>
            )}
            {(r.says || r.statement || r.cases != null || r.limits?.length || r.assumes?.length) && (
              <Section title={t("What it says")}>
                <Statement of={r} />
                <Bounds of={r} />
              </Section>
            )}
            {(r.measured?.length ?? 0) > 0 && (
              <Section title={t("Measured")}>
                {r.measured?.map((m) => {
                  const middle = [...m.samples].sort((a, b) => a - b)[Math.floor(m.samples.length / 2)] ?? 0;
                  const spread = { low: Math.min(...m.samples), high: Math.max(...m.samples), middle, repeats: m.samples.length };
                  return <Measure key={m.name} alone of={{ evidence: r.id, check: r.check, name: m.name, unit: m.unit, more_is_better: m.more_is_better ?? false, after: spread, samples: m.samples, base: [], difference: "unknown" }} />;
                })}
              </Section>
            )}
            {v.claims.length > 0 && (
              <Section title={t("Shows these claims")}>
                <ul className="plain-list">
                  {v.claims.map((c) => (
                    <li key={c.claim.id} className="shows">
                      {/* What a ticket asks for is on the ticket, and has no page of its own. */}
                      <Link to={"ticket" in c.claim.from ? `/at/ticket:${c.claim.from.ticket.ticket}` : `/evidence/c/${c.claim.id}`} dir="auto">
                        {c.claim.text}
                      </Link>
                      <span className="muted" dir="auto">
                        {c.link.reading}
                      </span>
                      {c.link.accepted ? (
                        <StatusMark mark="done" tone="good">
                          {t("Fit confirmed")}
                        </StatusMark>
                      ) : (
                        <StatusMark mark="dashed">{t("Nobody confirmed that it fits")}</StatusMark>
                      )}
                    </li>
                  ))}
                </ul>
              </Section>
            )}
            <Again of={v} />
          </ObjectPage>
        );
      }}
    </Loaded>
  );
}

/** Whose reports count, and what has to be accepted by a person. */
function Settings() {
  const { repo = "" } = useParams();
  const read = useRead("evidence.policy", { repo });
  const members = [...useMembers().values()].filter((m) => m.active);
  // Only what was changed here, so that what someone else changed meanwhile stays.
  const [changed, setChanged] = useState<Record<string, boolean>>({});
  const saved = (read.data?.now.trusted ?? []).map((x) => x.member);
  const trusted = [...saved.filter((m) => changed[m] !== false), ...Object.keys(changed).filter((m) => changed[m] && !saved.includes(m))];
  return (
    <Page title={useName(repo)} crumbs={[home]} tabs={<RepoTabs repo={repo} />}>
      <Loaded read={read}>
        {({ now, before }) => (
          <div className="evidence-settings">
            <Form
              op="evidence.set_policy"
              editing={`evidence_policy:${now.repo}`}
              submit={t("Save")}
              onDone={() => toast({ text: t("Settings saved") })}
              input={(f) => ({
                repo,
                settings: {
                  matches_accepted: f.get("matches") === "on",
                  warnings_accepted: f.get("warnings") === "on",
                  retries_count: f.get("retries") === "on",
                  tries_without: f.get("without") === "on",
                  keep_days: f.get("days") ? Number(f.get("days")) : null,
                  trusted: trusted.map((member) => now.trusted?.find((x) => x.member === member) ?? { member }),
                },
                reason: String(f.get("reason")),
              })}
            >
              <CheckField name="matches" defaultChecked={now.matches_accepted ?? false} label={t("A reviewer has to confirm that each check fits its claim")} hint={t("Always needed for changes that merge with nobody watching.")} />
              <CheckField name="warnings" defaultChecked={now.warnings_accepted ?? false} label={t("A person has to accept each weakened check")} />
              <CheckField name="retries" defaultChecked={now.retries_count ?? true} label={t("A pass after a retry counts")} />
              <CheckField name="without" defaultChecked={now.tries_without ?? true} label={t("Try the tests of agents without their change")} hint={t("A test that passes there too shows nothing. It runs once for each version, after two quiet minutes.")} />
              <div className="trusted">
                <Picker label={t("Accept reports sent in by")} options={members.filter((m) => !trusted.includes(m.id)).map((m) => ({ value: m.id, name: m.name }))} onPick={(m) => setChanged({ ...changed, [m]: true })} />
                <p className="hint">{t("Results that are sent in from elsewhere count only if they come from these. They stay labelled as reported.")}</p>
                <ul className="plain-list">
                  {trusted.map((m) => (
                    <li key={m}>
                      <Who id={m} />
                      <button type="button" className="button quiet" onClick={() => setChanged({ ...changed, [m]: false })}>
                        {t("Remove")}
                      </button>
                    </li>
                  ))}
                </ul>
              </div>
              <TextField name="days" type="number" label={t("Days to keep evidence")} hint={t("What justified a merge is kept for good. Without a number, everything is.")} defaultValue={now.keep_days ? String(now.keep_days) : ""} />
              <TextField name="reason" label={t("Why")} hint={t("Whoever this stops reads it, so that they can tell what it is for.")} rows={2} required />
            </Form>
            {before.length > 0 && (
              <details className="fold">
                <summary>{plural(before.length, { one: "{n} earlier version", other: "{n} earlier versions" })}</summary>
                <ul className="plain-list">
                  {before.map((b) => (
                    <li key={b.version}>
                      {b.version > 0 ? <By of={b.set_by} /> : t("As every repository begins")} {b.set_at > 0 && <Time at={b.set_at} />}
                    </li>
                  ))}
                </ul>
              </details>
            )}
          </div>
        )}
      </Loaded>
    </Page>
  );
}

export function Evidence() {
  return (
    <Routes>
      <Route path="r/:repo" element={<Properties />} />
      <Route path="c/:claim" element={<ClaimPage />} />
      <Route path="r/:repo/results" element={<Results />} />
      <Route path="r/:repo/results/:report" element={<Report />} />
      <Route path="r/:repo/compare" element={<Compare />} />
      <Route path="r/:repo/settings" element={<Settings />} />
      <Route path="pull/:pull" element={<Change />} />
      <Route path="compare/*" element={<Comparison />} />
      <Route path="e/:id" element={<Kept />} />
      <Route index element={<Repositories />} />
      <Route path="*" element={<NotHere />} />
    </Routes>
  );
}
