import { Plus } from "lucide-react";
import { useDeferredValue, useRef, useState } from "react";
import type { AgentApprovals, BranchRule, ChangeKind, MayPush, Method, OneCheckGiven, OutsideCheck, RepoView, Rule, RuleTrial, Strength, Subject } from "../../api/ops.gen";
import { Link } from "react-router";
import { useRead } from "../../api/client";
import * as links from "./links";
import { list, plural, t } from "../../text";
import { CheckField, FormButton, Loaded, Notice, Picker, SelectField, StatusMark, Tag, TextField, keyOf, SubjectName, Time, subjectFrom, useNames, useSubjects, useTeams } from "../../ui";
import { CriticalOf, OwnersOf, TemplatesOf } from "./Owned";
import { RepoPage } from "./parts";
import { Unattended } from "./Unattended";

export const strengths: [Strength, string][] = [
  ["proved", t("Proved")],
  ["checked_within_limits", t("Checked within limits")],
  ["tested", t("Tested")],
  ["demonstrated", t("Demonstrated")],
  ["reviewed", t("Reviewed")],
];
const kinds: [ChangeKind, string][] = [
  ["critical_code", t("Critical code")],
  ["permissions", t("Permissions")],
  ["stored_data", t("Stored data")],
  ["public_interface", t("Public interface")],
  ["dependencies", t("Dependencies")],
  ["configuration", t("Configuration")],
  ["cost", t("Cost")],
];
const pushes: [string, string][] = [
  ["nobody", t("Nobody, only pull requests")],
  ["managers", t("Those who manage the repository")],
  ["writers", t("Everyone who can write")],
];
const named = (x: MayPush | undefined): x is { only: Subject[] } => typeof x === "object";
const methods: [Method, string][] = [
  ["merge", t("Keep the commits, and join them with one more")],
  ["squash", t("One commit with everything")],
  ["rebase", t("Keep the commits, made again on top of the branch")],
];
const isWithin = (x: AgentApprovals | undefined): x is { within: string[] } => typeof x === "object";
const isMember = (s: Subject): s is { member: string } => "member" in s;

/** What the rule says, one sentence for each part. */
function useSentences(): (r: BranchRule) => string[] {
  const name = useNames();
  const teams = useTeams();
  const who = (all: Subject[]) => list(all.map((s) => (isMember(s) ? name(s.member) : (teams.get(s.team) ?? t("a team")))));
  return (r) => {
    const out: string[] = [];
    if (r.push === "nobody") out.push(t("Changes come in only through pull requests."));
    else if (r.push === "managers") out.push(t("Only those who manage the repository can push directly."));
    else if (named(r.push)) out.push(t("Only {who} can push directly.", { who: who(r.push.only) }));
    if (r.checks?.length) out.push(t("These checks have to pass on exactly what goes in: {checks}. Nobody can skip them.", { checks: list(r.checks) }));
    for (const c of r.reported ?? []) out.push(t("{check} has to pass as {who} reports it, on exactly what goes in. Nobody can skip it.", { check: c.check, who: name(c.by) }));
    if (r.queue) out.push(t("Everything goes in through the merge queue."));
    if (r.approvals) out.push(plural(r.approvals, { one: "{n} approval is needed.", other: "{n} approvals are needed." }));
    for (const e of r.evidence ?? []) {
      const level = strengths.find(([s]) => s === e.at_least)?.[1] ?? e.at_least;
      const because = (e.kinds ?? []).map((k) => kinds.find(([x]) => x === k)?.[1].toLowerCase() ?? k);
      if (because.length) {
        out.push(e.paths?.length ? t("Changes to {paths} that touch {kinds} need evidence of this strength or more: {level}.", { paths: list(e.paths), kinds: list(because), level }) : t("Changes that touch {kinds} need evidence of this strength or more: {level}.", { kinds: list(because), level }));
      } else out.push(e.paths?.length ? t("Changes to {paths} need evidence of this strength or more: {level}.", { paths: list(e.paths), level }) : t("Every change needs evidence of this strength or more: {level}.", { level }));
    }
    if (r.evidence?.some((e) => e.before_and_after)) out.push(t("A recording or picture from before and after is needed too."));
    const more = r.critical;
    if (more?.approvals && more.approvals > (r.approvals ?? 0)) out.push(plural(more.approvals, { one: "{n} approval is needed for changes to critical code.", other: "{n} approvals are needed for changes to critical code." }));
    if (more?.evidence) out.push(t("Changes to critical code need evidence of this strength or more: {level}.", { level: strengths.find(([s]) => s === more.evidence)?.[1] ?? more.evidence }));
    const review = r.review;
    if (review?.agents === "always") out.push(t("Approvals by agents count."));
    else if (isWithin(review?.agents)) out.push(t("Approvals by agents count for changes that touch nothing but {paths}.", { paths: list(review.agents.within) }));
    if (review?.same_sponsor) out.push(t("Agents with the same sponsor can approve each other's work."));
    if (review?.not_by_askers) out.push(t("Approvals by those who asked for the work or sponsor it do not count."));
    if (review?.keep) out.push(t("Approvals go on counting after new commits."));
    if (review?.threads) out.push(t("Conversations that people started have to be resolved."));
    if (review?.allow_untrusted) out.push(t("A pull request can merge by itself with contents from outside that nobody with write access accepted."));
    const method = methods.find(([m]) => m === r.method);
    if (method) out.push(t("How pull requests go in: {how}.", { how: method[1] }));
    if (r.linear) out.push(t("No merge commits."));
    if (r.signed) out.push(t("Only commits signed by someone known."));
    out.push(r.allow_rewrite ? t("Commits can be taken off the branch.") : t("Nobody can take commits off the branch."));
    out.push(r.allow_delete ? t("The branch can be deleted.") : t("The branch cannot be deleted."));
    if (r.bypass?.length) out.push(t("{who} can merge without the approvals or evidence, giving a reason that is recorded.", { who: who(r.bypass) }));
    return out;
  };
}

export const words = (x: FormDataEntryValue | null): string[] =>
  String(x ?? "")
    .split(/[\n,]/)
    .map((s) => s.trim())
    .filter(Boolean);

/** Members and teams, chosen one by one. Those chosen go with the form, under `into`. */
function SubjectsField(p: { into: string; label: string; hint: string; now: Subject[] }) {
  const [chosen, setChosen] = useState(p.now.map(keyOf));
  const options = useSubjects();
  return (
    <div className="subjects" data-own-state>
      <Picker label={p.label} options={options.filter((o) => !chosen.includes(o.value))} onPick={(key) => setChosen([...chosen, key])} />
      <p className="hint">{p.hint}</p>
      {chosen.length > 0 && (
        <ul>
          {chosen.map((key) => (
            <li key={key}>
              <input type="hidden" name={p.into} value={key} />
              <SubjectName subject={subjectFrom(key)} />
              <button type="button" className="button quiet" onClick={() => setChosen(chosen.filter((c) => c !== key))}>
                {t("Take out")}
                <span className="unseen">{options.find((o) => o.value === key)?.name}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
const chosenIn = (form: FormData, into: string): Subject[] => form.getAll(into).map((x) => subjectFrom(String(x)));

/** What a rule that only reports would have refused since it was last changed. */
function OnTrial({ repo, trial }: { repo: Whose; trial: RuleTrial | undefined }) {
  if (!trial) return <p className="hint">{t("It would have refused nothing so far.")}</p>;
  return (
    <div className="so-far">
      <p>{plural(trial.refused, { one: "It would have refused {n} change so far.", other: "It would have refused {n} changes so far." })}</p>
      <ul>
        {trial.latest.map((x) => (
          <li key={`${x.at} ${x.commit}`}>
            <span className="mono">{x.branch}</span>{" "}
            {x.commit && (
              <Link className="mono" to={links.commit(repo.name, x.commit)}>
                {x.commit.slice(0, 7)}
              </Link>
            )}{" "}
            <SubjectName subject={{ member: x.by.member }} /> <Time at={x.at} />
            <p className="hint">{x.missing.join(" ")}</p>
          </li>
        ))}
      </ul>
    </div>
  );
}

/** Checks that another service runs: who it signs in as, and what it calls each. */
function ReportedField(p: { now: OutsideCheck[] }) {
  // Each has a number of its own, so that taking one out leaves what was typed for the others.
  const [chosen, setChosen] = useState(p.now.map((c, id) => ({ ...c, id })));
  const next = useRef(p.now.length);
  const name = useNames();
  const options = useSubjects().filter((o) => o.value.startsWith("member:"));
  const add = (key: string) => {
    const who = subjectFrom(key);
    if (isMember(who)) setChosen([...chosen, { check: "", by: who.member, id: next.current++ }]);
  };
  return (
    <div className="subjects" data-own-state>
      <Picker label={t("Checks that another service reports")} options={options} onPick={add} />
      <p className="hint">{t("Choose the member that the service signs in as. What anyone else reports under the same name does not count.")}</p>
      {chosen.length > 0 && (
        <ul>
          {chosen.map((c) => (
            <li key={c.id}>
              <input type="hidden" name="reported_by" value={c.by} />
              <SubjectName subject={{ member: c.by }} />
              <input name="reported" className="mono" defaultValue={c.check} required maxLength={200} autoFocus={c.check === ""} autoComplete="off" spellCheck={false} aria-label={t("Check that {name} reports", { name: name(c.by) })} placeholder={t("Name of the check")} />
              <button type="button" className="button quiet" onClick={() => setChosen(chosen.filter((x) => x.id !== c.id))}>
                {t("Take out")}
                <span className="unseen">{name(c.by)}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
function reportedIn(form: FormData): OutsideCheck[] {
  const by = form.getAll("reported_by").map(String);
  return form.getAll("reported").map((check, i) => ({ check: String(check).trim(), by: by[i] ?? "" }));
}

/** All that a rule asks, without who set it and when. What the form does not show stays as it is. */
function asked(r: Rule): BranchRule {
  const { id: _id, repo: _repo, version: _version, set_by: _by, set_at: _at, removed: _removed, ...rule } = r;
  return rule;
}

type Whose = Pick<RepoView, "id" | "name" | "default_branch">;
/** All repositories of the organization, there now or later. */
export const every: Whose = { id: "*", name: "*", default_branch: "main" };

/** Says which of these checks no workflow gives. A rule can come before its workflow, so nothing is refused. */
function NobodyGives(p: { repo: Whose; checks: string[]; queue: boolean }) {
  const asked = p.checks.slice(0, 100);
  const given = useRead("checks.given", { repo: p.repo.id, checks: asked }, asked.length > 0 && p.repo.id !== every.id).data?.checks ?? [];
  const missing = given.filter((c) => asked.includes(c.check) && (c.gives === "nothing" || c.gives === "off" || (p.queue && c.gives === "not_for_queue")));
  if (asked.length === 0 || missing.length === 0) return null;
  const says = (c: OneCheckGiven) =>
    c.gives === "off"
      ? t("The workflow that has the check {check} is not turned on.", { check: c.check })
      : c.gives === "nothing"
        ? t("No workflow here has a step with the check {check}.", { check: c.check })
        : t("The workflow that has the check {check} does not start on queue.testing, so not for the merge queue.", { check: c.check });
  return (
    <div className="rule-missing" role="status">
      {missing.map((c) => (
        <StatusMark key={c.check} mark="dashed" tone="wait">
          {says(c)}
        </StatusMark>
      ))}
      <p className="small">
        {t("Until that changes, nothing that needs it can merge.")} <Link to={links.workflows(p.repo.id)}>{t("Workflows")}</Link>
      </p>
    </div>
  );
}

export function RuleForm(p: { repo: Whose; rule?: Rule }) {
  const r = p.rule;
  const evidence = r?.evidence?.[0];
  const review = r?.review;
  const [checks, setChecks] = useState(r?.checks ?? []);
  const [queue, setQueue] = useState(r?.queue ?? false);
  const [push, setPush] = useState(named(r?.push) ? "named" : (r?.push ?? "nobody"));
  const [agents, setAgents] = useState(isWithin(review?.agents) ? "within" : (review?.agents ?? "never"));
  return (
    <FormButton
      op="code.set_rule"
      label={r ? t("Change") : t("Add a rule")}
      editing={r && `branch_rule:${r.id}`}
      {...(r ? {} : { primary: true, icon: <Plus aria-hidden="true" /> })}
      submit={t("Save rule")}
      input={(form) => {
        const strength = String(form.get("strength"));
        const more = Number(form.get("critical_approvals")) || 0;
        const stronger = String(form.get("critical_strength"));
        return {
          repo: p.repo.id,
          id: r?.id ?? null,
          rule: {
            ...(r && asked(r)),
            pattern: String(form.get("pattern")).trim(),
            report_only: form.get("report_only") === "on",
            push: push === "named" ? { only: chosenIn(form, "pushers") } : (push as "nobody"),
            checks: words(form.get("checks")),
            reported: reportedIn(form),
            queue: form.get("queue") === "on",
            approvals: Number(form.get("approvals")) || 0,
            evidence: strength ? [{ ...evidence, at_least: strength as Strength, paths: words(form.get("paths")), kinds: kinds.map(([k]) => k).filter((k) => form.get(`kind-${k}`) === "on"), before_and_after: form.get("before_and_after") === "on" }, ...(r?.evidence?.slice(1) ?? [])] : [],
            critical: more || stronger ? { approvals: more, evidence: (stronger || null) as Strength | null } : null,
            review: {
              agents: agents === "within" ? { within: words(form.get("agent_paths")) } : (agents as "never"),
              same_sponsor: form.get("same_sponsor") === "on",
              not_by_askers: form.get("not_by_askers") === "on",
              keep: form.get("keep") === "on",
              threads: form.get("threads") === "on",
              allow_untrusted: form.get("allow_untrusted") === "on",
            },
            method: (String(form.get("method")) || null) as Method | null,
            linear: form.get("linear") === "on",
            signed: form.get("signed") === "on",
            allow_rewrite: form.get("allow_rewrite") === "on",
            allow_delete: form.get("allow_delete") === "on",
            bypass: chosenIn(form, "bypass"),
          },
          reason: String(form.get("reason")),
        };
      }}
    >
      <TextField name="pattern" label={t("Branches")} hint={t("A name such as main, or a pattern such as release/*")} defaultValue={r?.pattern ?? p.repo.default_branch} required mono autoFocus />
      <SelectField name="push" label={t("Who can push directly")} defaultValue={push} onChange={setPush} options={[...pushes, ["named", t("Only those chosen here")] as [string, string]].map(([value, name]) => ({ value, name }))} />
      {push === "named" && <SubjectsField into="pushers" label={t("Can push directly")} hint={t("They also need write access.")} now={named(r?.push) ? r.push.only : []} />}
      <TextField name="checks" label={t("Checks that have to pass")} hint={t("One on each line. They run on exactly what would be on the branch, and nobody can skip them.")} rows={2} defaultValue={r?.checks?.join("\n") ?? ""} mono onChange={(text) => setChecks(words(text))} />
      <NobodyGives repo={p.repo} checks={useDeferredValue(checks)} queue={queue} />
      <ReportedField now={r?.reported ?? []} />
      <TextField name="approvals" label={t("Approvals")} type="number" defaultValue={String(r?.approvals ?? 0)} />
      <SelectField
        name="agents"
        label={t("Approvals by agents")}
        defaultValue={agents}
        onChange={setAgents}
        options={[
          { value: "never", name: t("Do not count") },
          { value: "always", name: t("Count") },
          { value: "within", name: t("Count for some files") },
        ]}
      />
      {agents === "within" && <TextField name="agent_paths" label={t("Files that agents can approve")} hint={t("Patterns such as docs/**, one on each line")} rows={1} defaultValue={isWithin(review?.agents) ? review.agents.within.join("\n") : ""} required mono />}
      {agents !== "never" && <CheckField name="same_sponsor" label={t("Agents with the same sponsor can approve each other's work")} defaultChecked={review?.same_sponsor ?? false} />}
      <CheckField name="not_by_askers" label={t("Whoever asked for the work or sponsors it cannot approve it")} defaultChecked={review?.not_by_askers ?? false} />
      <CheckField name="keep" label={t("Approvals go on counting after new commits")} defaultChecked={review?.keep ?? false} />
      <CheckField name="threads" label={t("Conversations that people started have to be resolved")} defaultChecked={review?.threads ?? false} />
      <CheckField name="allow_untrusted" label={t("Merge by itself also what came from outside")} hint={t("Contents that nobody with write access accepted can then run with this branch's secrets.")} defaultChecked={review?.allow_untrusted ?? false} />
      <SelectField name="strength" label={t("Evidence")} defaultValue={evidence?.at_least ?? ""} options={[{ value: "", name: t("Not required") }, ...strengths.map(([value, name]) => ({ value, name }))]} />
      <TextField name="paths" label={t("Evidence only for changes to")} hint={t("Patterns such as billing/**, one on each line")} rows={1} defaultValue={evidence?.paths?.join("\n") ?? ""} mono />
      <fieldset className="field kinds">
        <legend className="label">{t("Evidence only for changes that touch")}</legend>
        <p className="hint">{t("Every change, if none is chosen.")}</p>
        {kinds.map(([k, name]) => (
          <CheckField key={k} name={`kind-${k}`} label={name} defaultChecked={evidence?.kinds?.includes(k) ?? false} />
        ))}
      </fieldset>
      <CheckField name="before_and_after" label={t("Also a recording or picture from before and after")} defaultChecked={evidence?.before_and_after ?? false} />
      <TextField name="critical_approvals" label={t("Approvals for critical code")} hint={t("If a change touches code marked in .forge/critical")} type="number" defaultValue={String(r?.critical?.approvals ?? 0)} />
      <SelectField name="critical_strength" label={t("Evidence for critical code")} defaultValue={r?.critical?.evidence ?? ""} options={[{ value: "", name: t("The same as for other code") }, ...strengths.map(([value, name]) => ({ value, name }))]} />
      <CheckField name="queue" label={t("Use the merge queue")} hint={t("Changes go in one after the other, each tested together with those before it.")} defaultChecked={r?.queue ?? false} onChange={setQueue} />
      <SelectField name="method" label={t("How pull requests go in")} defaultValue={r?.method ?? ""} options={[{ value: "", name: t("As fits the other rules") }, ...methods.map(([value, name]) => ({ value, name }))]} />
      <CheckField name="linear" label={t("No merge commits")} defaultChecked={r?.linear ?? false} />
      <CheckField name="signed" label={t("Only signed commits")} hint={t("By a member who has added their key, or made here on screen.")} defaultChecked={r?.signed ?? false} />
      <CheckField name="allow_rewrite" label={t("Commits can be taken off the branch")} defaultChecked={r?.allow_rewrite ?? false} />
      <CheckField name="allow_delete" label={t("The branch can be deleted")} defaultChecked={r?.allow_delete ?? false} />
      <SubjectsField into="bypass" label={t("Can merge without approvals or evidence")} hint={t("They give a reason, which is recorded. Nobody can merge without the checks.")} now={r?.bypass ?? []} />
      <CheckField name="report_only" label={t("Only report")} hint={t("Try the rule first: it says what it would have refused, and refuses nothing.")} defaultChecked={r?.report_only ?? false} />
      <TextField name="reason" label={t("Why")} hint={t("Whoever this stops reads it, so that they can tell what it is for.")} rows={2} required />
    </FormButton>
  );
}

/** One rule, with what it asks for. */
export function OneRule(p: { rule: Rule; repo: Whose; manages: boolean; trial?: RuleTrial | undefined }) {
  const { rule: x, repo } = p;
  const say = useSentences();
  return (
    <section>
      <header>
        <h2>
          <span className="mono">{x.pattern}</span> {x.report_only && <Tag tone="wait">{t("Only reports")}</Tag>}
          {x.repo !== repo.id && <Tag>{t("From the organization")}</Tag>}
        </h2>
        {p.manages && (
          <span className="actions">
            <RuleForm repo={repo} rule={x} />
            <FormButton op="code.remove_rule" label={t("Remove")} submit={t("Remove")} input={(form) => ({ repo: repo.id, id: x.id, reason: String(form.get("reason")) })}>
              <TextField name="reason" label={t("Why is it not needed any more?")} rows={2} required autoFocus />
            </FormButton>
          </span>
        )}
      </header>
      <ul>
        {say(x).map((line) => (
          <li key={line}>
            <StatusMark mark={x.report_only ? "dashed" : "done"}>{line}</StatusMark>
          </li>
        ))}
      </ul>
      <NobodyGives repo={repo} checks={x.checks ?? []} queue={x.queue ?? false} />
      {x.report_only &&
        (repo.id === every.id ? (
          <p className="hint">{t("What it would have refused is listed with the rules of each repository.")}</p>
        ) : (
          <OnTrial repo={repo} trial={p.trial} />
        ))}
    </section>
  );
}

export function Rules(p: { repo: RepoView }) {
  const { repo } = p;
  const read = useRead("code.rules", { repo: repo.id });
  const manages = repo.access === "manage";
  return (
    <RepoPage repo={repo} at="rules" actions={manages && <RuleForm repo={repo} />}>
      <Loaded
        read={read}
        empty={(r) =>
          r.rules.length === 0 && (
            <Notice title={t("No rules")}>
              <p>{t("Everyone who can write can push to every branch. A rule says what has to be true first, such as which checks pass.")}</p>
            </Notice>
          )
        }
      >
        {(r) => (
          <div className="rules">
            {r.rules.map((x) => (
              <OneRule key={x.id} rule={x} repo={repo} manages={manages && x.repo === repo.id} trial={r.trials?.find((y) => y.rule === x.id)} />
            ))}
          </div>
        )}
      </Loaded>
      {!repo.empty && (
        <div className="rules">
          <OwnersOf repo={repo} />
          <CriticalOf repo={repo} />
          <TemplatesOf repo={repo} />
        </div>
      )}
      <Unattended repo={repo} />
    </RepoPage>
  );
}
