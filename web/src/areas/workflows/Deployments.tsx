// Where things are deployed to, and each deployment on its way there (CI-12, CI-13).
import { ExternalLink } from "lucide-react";
import { type ReactNode, useState } from "react";
import { Link, useParams } from "react-router";
import { useRead } from "../../api/client";
import type { DeployPolicy, Deployment, Ops, TargetNow } from "../../api/ops.gen";
import { list, number, plural, rich, t } from "../../text";
import { Act, By, CheckField, EvidenceOf, Facts, FormButton, Loaded, Notice, ObjectPage, Reference, RunMark, Section, Side, StatusMark, Tag, TextField, Time, Who, useNames } from "../../ui";
import { Commit, PlaceField, PlaceName, Told, useWhere, percent } from "./common";
import { DeploymentMark, percentOut } from "./marks";

const words = (form: FormData, name: string): string[] =>
  String(form.get(name) ?? "")
    .split(/[\s,]+/)
    .filter(Boolean);

function TargetFields(p: { target?: TargetNow["target"] }) {
  const policy: DeployPolicy = p.target?.policy ?? {};
  return (
    <>
      {!p.target && (
        <>
          <PlaceField hint={t("Workflows of this place, and of places in it, can deploy to it.")} />
          <TextField name="name" label={t("Name")} hint={t("As workflows write it, such as production.")} required mono />
        </>
      )}
      <TextField name="url" label={t("Address")} hint={t("Where people see it.")} type="url" {...(p.target?.url ? { defaultValue: p.target.url } : {})} />
      <TextField name="approvals" label={t("Approvals needed")} type="number" required defaultValue={String(policy.approvals ?? 0)} />
      <TextField name="branches" label={t("Only from these branches")} hint={t("Such as main or release/*. Any, if left empty.")} mono defaultValue={(policy.branches ?? []).join(" ")} />
      <CheckField name="own" label={t("Whoever asked for a deployment can also approve it")} defaultChecked={policy.own ?? false} />
      <CheckField
        name="keep_older"
        label={t("Deploy every version in line")}
        hint={t("Otherwise a newer one takes the place of those that wait.")}
        defaultChecked={policy.keep_older ?? false}
      />
      <CheckField
        name="production"
        label={t("People depend on what runs there")}
        hint={t("If a deployment fails, it is the first thing that whoever manages the place sees on Now.")}
        defaultChecked={policy.production ?? p.target?.name === "production"}
      />
    </>
  );
}
const policyOf = (form: FormData, before?: DeployPolicy): DeployPolicy => ({
  ...before,
  approvals: Number(form.get("approvals")),
  branches: words(form, "branches"),
  own: form.get("own") !== null,
  keep_older: form.get("keep_older") !== null,
  // A new one that is called production is, whether or not that was ticked.
  ...(before || form.get("production") !== null ? { production: form.get("production") !== null } : {}),
});

function InTarget(p: { label: string; deployment: Deployment | null | undefined; none: string }) {
  const d = p.deployment;
  return (
    <div className="in-target">
      <h3>{p.label}</h3>
      {d ? (
        <>
          <Reference subject={`deployment:${d.id}`} />
          <span className="muted small">
            <Commit id={d.contents.commit} /> <Time at={d.live_at ?? d.began_at ?? d.created_at} />
          </span>
        </>
      ) : (
        <span className="muted">{p.none}</span>
      )}
    </div>
  );
}

function policyInWords(policy: DeployPolicy, name: (id: string) => string): string[] {
  const { approvals = 0, approvers = [], branches = [] } = policy;
  return [
    approvals === 0
      ? t("Needs no approval")
      : approvers.length
        ? plural(approvals, { one: "Needs an approval by {who}", other: "Needs {n} approvals by {who}" }, { who: list(approvers.map(name)) })
        : plural(approvals, { one: "Needs an approval", other: "Needs {n} approvals" }),
    ...(branches.length ? [t("Only from {branches}", { branches: list(branches) })] : []),
  ];
}

function OneTarget(p: { now: TargetNow; place: boolean }) {
  const { target, live, busy, waiting } = p.now;
  const names = useNames();
  // The first page has the latest, and five of them are shown.
  const history = useRead("deployments.list", { place: target.place, target: target.name });
  const before = (history.data?.items ?? []).filter((d) => d.id !== live?.id && d.id !== busy?.id && !waiting.some((w) => w.id === d.id));
  const earlier = before.slice(0, 5);
  const bad = earlier.filter((d) => d.state === "rolled_back" || d.state === "failed").length;
  return (
    <section className="target">
      <header>
        <h2>
          <bdi>{target.name}</bdi>
          {p.place && (
            <span className="muted small">
              <PlaceName scope={target.place} />
            </span>
          )}
        </h2>
        <span className="workflows-fact-actions">
          {target.url && (
            <a className="button quiet" href={target.url} target="_blank" rel="noreferrer">
              <ExternalLink aria-hidden="true" />
              {t("Open")}
            </a>
          )}
          <FormButton op="targets.set" editing={`target:${target.place}/${target.name}`} label={t("Change")} input={(form) => ({ place: target.place, name: target.name, url: String(form.get("url")) || null, policy: policyOf(form, target.policy) })}>
            <TargetFields target={target} />
          </FormButton>
          <Act op="targets.remove" input={{ place: target.place, name: target.name }} />
        </span>
      </header>
      <p className="muted small target-policy">
        {policyInWords(target.policy, names).map((x) => (
          <span key={x}>{x}</span>
        ))}
      </p>
      <div className="target-now">
        <InTarget label={t("Live")} deployment={live} none={t("Nothing yet")} />
        <InTarget label={t("On its way")} deployment={busy} none={t("Nothing")} />
        <div className="in-target">
          <h3>{t("In line")}</h3>
          {waiting.length === 0 && <span className="muted">{t("Nothing")}</span>}
          {waiting.map((d) => (
            <Reference key={d.id} subject={`deployment:${d.id}`} />
          ))}
        </div>
      </div>
      {earlier.length > 0 && (
        <details>
          <summary>
            {before.length > earlier.length ? t("The last {n} earlier deployments", { n: earlier.length }) : plural(earlier.length, { one: "{n} earlier deployment", other: "{n} earlier deployments" })}{" "}
            {bad > 0 && (
              <StatusMark mark="failed" tone="bad">
                {plural(bad, { one: "{n} went wrong", other: "{n} went wrong" })}
              </StatusMark>
            )}
          </summary>
          <ul className="earlier">
            {earlier.map((d) => (
              <li key={d.id}>
                <Reference subject={`deployment:${d.id}`} />
                <span className="muted small">
                  <Commit id={d.contents.commit} /> <Time at={d.created_at} />
                </span>
              </li>
            ))}
          </ul>
        </details>
      )}
    </section>
  );
}

export function Targets() {
  const place = useWhere();
  const read = useRead("targets.list", place ? { place } : {});
  const add = (
    <FormButton op="targets.set" editing={undefined} label={t("New target")} input={(form) => ({ place: String(form.get("place")), name: String(form.get("name")), url: String(form.get("url")) || null, policy: policyOf(form) })}>
      <TargetFields />
    </FormButton>
  );
  return (
    <Loaded
      read={read}
      empty={(r) =>
        r.targets.length === 0 && (
          <Notice title={t("Nowhere to deploy to yet")}>
            <p>{t("A target is somewhere your work runs, such as staging or production. It says who has to approve, and shows what is live and what waits.")}</p>
            {add}
          </Notice>
        )
      }
    >
      {(r) => (
        <>
          <div>{add}</div>
          <div className="targets">
            {r.targets.map((x) => (
              <OneTarget key={`${x.target.place}/${x.target.name}`} now={x} place={!place} />
            ))}
          </div>
        </>
      )}
    </Loaded>
  );
}

type Detail = Ops["deployments.get"]["output"];

/** Nothing is being done, and the next part goes out by itself later. */
const waitsForNext = (d: Deployment) => d.state === "in_progress" && !d.doing && d.next === "part" && !!d.not_before;

/** It is out as far as it goes for now, and its health is looked at later. */
const waitsForHealth = (d: Deployment) => d.state === "in_progress" && !d.doing && d.next === "health" && !!d.not_before;

/** The parts it goes out in, and how far it is. */
function Parts(p: { deployment: Deployment }) {
  const d = p.deployment;
  const going = d.state === "in_progress" || d.state === "paused";
  return (
    <ol className="parts" aria-label={t("Parts")}>
      {d.parts.map((share, i) => {
        const out = i < d.done;
        const now = going && i === d.done && !waitsForNext(d);
        const there = now && d.next === "health";
        return (
          <li key={share} data-out={out} data-now={now} style={{ flexGrow: Math.max(12, share - (d.parts[i - 1] ?? 0)) }}>
            <span className="part-bar" aria-hidden="true" />
            <strong className="tabular">{percent(share)}</strong>
            <span className="muted small">{out ? t("Out") : there && d.state !== "paused" ? t("Out") : now ? (d.state === "paused" ? t("Paused") : t("Now")) : going && i === d.done ? t("Next") : t("Not yet")}</span>
          </li>
        );
      })}
    </ol>
  );
}

function Approvals(p: { detail: Detail }) {
  const { deployment: d, approvals_needed, can_approve } = p.detail;
  const given = d.approvals ?? [];
  if (approvals_needed === 0 && given.length === 0) return null;
  const decide = (approve: boolean) => (
    <FormButton
      op="deployments.approve"
      label={approve ? t("Approve deployment") : t("Refuse")}
      primary={approve}
      input={(form) => ({ deployment: d.id, commit: d.contents.commit, approve, why: String(form.get("why") ?? "") })}
    >
      <p>
        {approve
          ? rich("Version {commit} goes to {target}.", { commit: <Commit id={d.contents.commit} />, target: <bdi>{d.target}</bdi> })
          : t("It will not go out. A new deployment has to be started for that.")}
      </p>
      <TextField name="why" label={t("Reason")} rows={2} required={!approve} autoFocus />
    </FormButton>
  );
  return (
    <Section title={t("Approvals")} actions={d.state === "approval" && <Tag tone="wait">{t("{given} of {needed}", { given: given.filter((a) => a.approved).length, needed: approvals_needed })}</Tag>}>
      {given.length > 0 && (
        <ul className="approvals">
          {given.map((a) => (
            <li key={`${a.by.member}-${a.at}`}>
              <StatusMark mark={a.approved ? "done" : "crossed"} tone={a.approved ? "good" : "bad"}>
                {a.approved ? t("Approved") : t("Refused")}
              </StatusMark>
              <By of={a.by} />
              <span className="muted small">
                <Time at={a.at} />
              </span>
              {a.why && <bdi>{a.why}</bdi>}
            </li>
          ))}
        </ul>
      )}
      {d.state === "approval" &&
        (can_approve ? (
          <div className="workflows-fact-actions">
            {decide(true)}
            {decide(false)}
          </div>
        ) : (
          <p className="muted">{t("Someone else has to approve it. It is not yours to approve, or you asked for it.")}</p>
        ))}
    </Section>
  );
}

function Actions(p: { deployment: Deployment }) {
  const { id, state } = p.deployment;
  const why = <TextField name="why" label={t("Reason")} rows={2} required autoFocus />;
  const input = (form: FormData) => ({ deployment: id, why: String(form.get("why")) });
  const back = (
    <FormButton op="deployments.roll_back" short={t("Roll back")} input={input}>
      {why}
    </FormButton>
  );
  switch (state) {
    case "approval":
    case "waiting":
      return (
        <>
          {state === "waiting" && !p.deployment.urgent && (
            <FormButton op="deployments.put_first" input={input}>
              {why}
            </FormButton>
          )}
          <Act op="deployments.withdraw" input={{ deployment: id }} />
        </>
      );
    case "in_progress":
      return (
        <>
          <FormButton op="deployments.pause" short={t("Pause")} input={input}>
            {why}
          </FormButton>
          {(waitsForNext(p.deployment) || waitsForHealth(p.deployment) || p.deployment.parts.length - p.deployment.done > 1) && (
            <Act op="deployments.promote" input={{ deployment: id }} label={waitsForHealth(p.deployment) ? (percentOut(p.deployment) === 100 ? t("Check now") : t("Check now, then to everyone")) : t("To everyone now")} />
          )}
          {back}
        </>
      );
    case "paused":
      return (
        <>
          <Act op="deployments.resume" input={{ deployment: id }} primary />
          {back}
        </>
      );
    case "live":
      return p.deployment.previous ? back : null;
    default:
      return null;
  }
}

/** It went back, and nothing newer went live since: what it brought is still not out. */
function useStillBack(d: Deployment): boolean {
  const { data } = useRead("deployments.list", { place: d.place, target: d.target }, d.state === "rolled_back");
  return d.state === "rolled_back" && data !== undefined && !data.items.some((x) => x.created_at > d.created_at && (x.state === "live" || x.state === "replaced"));
}

/** Where it stands, in a sentence. What the server noted once does not grow old here: a time that is to come is said as it is now. */
function Stands(p: { deployment: Deployment; brings: number }) {
  const { deployment: d } = p;
  const isBack = useStillBack(d);
  const out = <strong className="tabular">{percent(percentOut(d))}</strong>;
  if (waitsForHealth(d)) return <p>{rich("{out} have it. Its health is checked {when}.", { out, when: <Time at={d.not_before ?? 0} /> })}</p>;
  if (waitsForNext(d)) return <p>{rich("{out} have it. The next part goes out {when}.", { out, when: <Time at={d.not_before ?? 0} /> })}</p>;
  const bad = d.state === "failed" || d.state === "rolled_back";
  const reason = d.reason && !d.note?.includes(d.reason) ? d.reason : "";
  // Below it says how many have to agree, and who did.
  if (d.state === "approval" || (!d.note && !reason)) return null;
  return (
    <>
      <p className="run-note as-written" data-state={bad ? "failed" : d.state}>
        <Told text={d.note} /> {reason && <bdi>{reason}</bdi>} {d.state === "rolled_back" && d.taken_back_by && <By of={d.taken_back_by} />}
      </p>
      {isBack && (
        <p>
          {t("The version before runs again.")}{" "}
          {p.brings > 0 && plural(p.brings, { one: "The change below is merged and not out. The next deployment brings it again, unless it is reverted first.", other: "The {n} changes below are merged and not out. The next deployment brings them again, unless you revert the one that did it." })}
        </p>
      )}
    </>
  );
}

type Change = Detail["brings"][number];
function OneChange(p: { of: Change }) {
  const { pull, title, by, because = [], wanted } = p.of;
  return (
    <li>
      <Link to={`/at/${pull}`} dir="auto">
        {title || pull}
      </Link>
      {by && <Who id={by.member} />}
      {(wanted ?? 0) > 0 && <Tag>{plural(wanted ?? 0, { one: "{n} customer asked for it", other: "{n} customers asked for it" })}</Tag>}
      {because.map((b) => (
        <span key={b.path} className="brings-why small">
          {b.reason ? rich("{path}: {reason}", { path: <bdi className="mono">{b.path}</bdi>, reason: <bdi>{b.reason}</bdi> }) : rich("{path} decides what runs by itself", { path: <bdi className="mono">{b.path}</bdi> })}
        </span>
      ))}
    </li>
  );
}
/** How many of the changes that need no closer look are open at once. */
const MANY = 12;
/** What it changes for those who use it: first what touches critical code, then the rest. */
function Contents(p: { of: Change[]; commits: string[]; deployment: Deployment }) {
  const isBack = useStillBack(p.deployment);
  const [every, setEvery] = useState(false);
  const { of: all, commits } = p;
  const risky = all.filter((b) => b.is_risky);
  const rest = all.filter((b) => !b.is_risky);
  const shown = every ? rest : rest.slice(0, MANY);
  const tickets = all.flatMap((b) => b.tickets);
  return (
    <>
      {all.length > 0 && (
        <Section title={isBack ? plural(all.length, { one: "{n} change is not out", other: "{n} changes are not out" }) : plural(all.length, { one: "Brings {n} change", other: "Brings {n} changes" })}>
          {risky.length > 0 && (
            <>
              <h3>{t("Look closely")}</h3>
              <ul className="brings" aria-label={t("Look closely")}>
                {risky.map((b) => (
                  <OneChange key={b.pull} of={b} />
                ))}
              </ul>
            </>
          )}
          {risky.length > 0 && rest.length > 0 && <h3>{t("The rest")}</h3>}
          <ul className="brings" aria-label={risky.length > 0 ? t("The rest") : t("Changes")}>
            {shown.map((b) => (
              <OneChange key={b.pull} of={b} />
            ))}
          </ul>
          {shown.length < rest.length && (
            <button type="button" className="button quiet" onClick={() => setEvery(true)}>
              {t("Show all {n}", { n: rest.length })}
            </button>
          )}
        </Section>
      )}
      {tickets.length > 0 && (
        <Section title={t("Tickets it closes")} folded note={number(tickets.length)}>
          <ul className="brings">
            {tickets.map((x) => (
              <li key={x}>
                <Reference subject={x} plain />
              </li>
            ))}
          </ul>
        </Section>
      )}
      {commits.length > 0 && (
        <Section title={t("Commits")} folded={all.length > 0} note={number(commits.length)}>
          <p className="commits">
            {commits.slice(0, 40).map((c) => (
              <Commit key={c} id={c} />
            ))}
          </p>
        </Section>
      )}
    </>
  );
}

export function OneDeployment(): ReactNode {
  const { id = "" } = useParams();
  const read = useRead("deployments.get", { deployment: id });
  return (
    <Loaded read={read}>
      {(detail) => {
        const { deployment: d, previous, commits, brings, undoes } = detail;
        const facts: [string, ReactNode][] = [
          [t("Target"), <bdi key="t">{d.target}</bdi>],
          [t("Where"), <PlaceName key="p" scope={d.place} />],
          [t("Asked by"), <By key="w" of={d.asked_by} />],
          [t("Run"), <Reference key="r" subject={`run:${d.run}`} plain />],
          [t("Created"), <Time key="c" at={d.created_at} />],
          ...(d.live_at ? [[t("Live"), <Time key="l" at={d.live_at} />] as [string, ReactNode]] : []),
          ...(d.not_before && d.state === "in_progress" ? [[t("Goes on"), <Time key="n" at={d.not_before} />] as [string, ReactNode]] : []),
        ];
        const wentWrong = d.state === "failed" || d.state === "rolled_back" || d.state === "paused";
        const more = Object.entries((d.given as Record<string, unknown> | null) ?? {});
        return (
          <ObjectPage
            key={d.id}
            subject={`deployment:${d.id}`}
            title={t("{name} to {target}", { name: d.name, target: d.target })}
            crumbs={[
              { name: t("Workflows"), to: "/workflows/runs" },
              { name: t("Deployments"), to: "/workflows/targets" },
            ]}
            status={<DeploymentMark state={d.state} percent={percentOut(d)} />}
            facts={
              <>
                <Commit id={d.contents.commit} />
                {d.urgent && <Tag tone="wait">{t("Urgent")}</Tag>}
              </>
            }
            actions={<Actions deployment={d} />}
            side={
              <>
                <Side title={t("About this deployment")}>
                  <Facts facts={facts} />
                </Side>
                {previous && (
                  <Side title={t("Goes back to")}>
                    <Reference subject={`deployment:${previous.id}`} />
                    <span className="muted">
                      <Commit id={previous.contents.commit} />
                    </span>
                  </Side>
                )}
              </>
            }
          >
            <Stands deployment={d} brings={brings.length} />
            {undoes.length > 0 && (
              <div className="notice boxed" role="alert">
                <strong>{plural(undoes.length, { one: "It would undo {n} commit that is live", other: "It would undo {n} commits that are live" })}</strong>
                <p>{t("The live version has them, and this one does not.")}</p>
                <p className="commits">
                  {undoes.map((c) => (
                    <Commit key={c} id={c} />
                  ))}
                </p>
              </div>
            )}
            {["waiting", "in_progress", "paused"].includes(d.state) && <Parts deployment={d} />}
            {d.state === "approval" && <Approvals detail={detail} />}
            <Contents of={brings} commits={commits} deployment={d} />
            {d.state === "approval" && (
              <Section title={t("How it goes out")}>
                <Parts deployment={d} />
              </Section>
            )}
            <EvidenceOf subject={`deployment:${d.id}`} />
            {d.state !== "approval" && <Approvals detail={detail} />}
            {(d.runs ?? []).length > 0 && (
              <Section title={t("What was done")} folded={!wentWrong} note={plural((d.runs ?? []).length, { one: "{n} step", other: "{n} steps" })}>
                <ol className="earlier">
                  {(d.runs ?? []).map((r) => (
                    <li key={r.run}>
                      <span>
                        {r.phase === "back" ? t("Went back") : r.phase === "health" ? t("Looked at its health at {percent}", { percent: percent(r.percent) }) : t("Went out to {percent}", { percent: percent(r.percent) })}
                      </span>
                      <PartRun run={r.run} />
                    </li>
                  ))}
                </ol>
              </Section>
            )}
            {more.length > 0 && (
              <Section title={t("Given by the steps before it")} folded>
                <pre className="output">{JSON.stringify(d.given, null, 2)}</pre>
              </Section>
            )}
          </ObjectPage>
        );
      }}
    </Loaded>
  );
}
function PartRun(p: { run: string }) {
  const run = useRead("runs.get", { run: p.run }).data?.run;
  return (
    <>
      <Reference subject={`run:${p.run}`} plain />
      {run && <RunMark run={run} />}
    </>
  );
}
