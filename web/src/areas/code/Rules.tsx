import { Plus } from "lucide-react";
import type { BranchRule, ChangeKind, MayPush, RepoView, Rule, Strength, Subject } from "../../api/ops.gen";
import { useRead } from "../../api/client";
import { list, plural, t } from "../../text";
import { Act, CheckField, FormButton, Loaded, Notice, SelectField, StatusMark, Tag, TextField, useNames } from "../../ui";
import { RepoPage } from "./parts";

const strengths: [Strength, string][] = [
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
const isMember = (s: Subject): s is { member: string } => "member" in s;

/** What the rule says, one sentence for each part. */
function useSentences(): (r: BranchRule) => string[] {
  const name = useNames();
  const who = (all: Subject[]) => list(all.map((s) => (isMember(s) ? name(s.member) : t("a team"))));
  return (r) => {
    const out: string[] = [];
    if (r.push === "nobody") out.push(t("Changes come in only through pull requests."));
    else if (r.push === "managers") out.push(t("Only those who manage the repository can push directly."));
    else if (named(r.push)) out.push(t("Only {who} can push directly.", { who: who(r.push.only) }));
    if (r.checks?.length) out.push(t("These checks have to pass on exactly what goes in: {checks}. Nobody can skip them.", { checks: list(r.checks) }));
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
    if (r.linear) out.push(t("No merge commits."));
    out.push(r.allow_rewrite ? t("Commits can be taken off the branch.") : t("Nobody can take commits off the branch."));
    out.push(r.allow_delete ? t("The branch can be deleted.") : t("The branch cannot be deleted."));
    if (r.bypass?.length) out.push(t("{who} can merge without the approvals or evidence, giving a reason that is recorded.", { who: who(r.bypass) }));
    return out;
  };
}

const words = (x: FormDataEntryValue | null): string[] =>
  String(x ?? "")
    .split(/[\n,]/)
    .map((s) => s.trim())
    .filter(Boolean);

function RuleForm(p: { repo: RepoView; rule?: Rule }) {
  const r = p.rule;
  const evidence = r?.evidence?.[0];
  return (
    <FormButton
      op="code.set_rule"
      label={r ? t("Change") : t("Add a rule")}
      {...(r ? { editing: { subject: `branch_rule:${r.id}`, version: r.version } } : { primary: true, icon: <Plus aria-hidden="true" /> })}
      submit={t("Save rule")}
      input={(form) => {
        const push = String(form.get("push"));
        const strength = String(form.get("strength"));
        return {
          repo: p.repo.id,
          id: r?.id ?? null,
          rule: {
            pattern: String(form.get("pattern")).trim(),
            report_only: form.get("report_only") === "on",
            push: push === "named" && named(r?.push) ? r.push : (push as "nobody"),
            checks: words(form.get("checks")),
            queue: form.get("queue") === "on",
            approvals: Number(form.get("approvals")) || 0,
            evidence: strength ? [{ ...evidence, at_least: strength as Strength, paths: words(form.get("paths")), kinds: kinds.map(([k]) => k).filter((k) => form.get(`kind-${k}`) === "on"), before_and_after: form.get("before_and_after") === "on" }, ...(r?.evidence?.slice(1) ?? [])] : [],
            linear: form.get("linear") === "on",
            allow_rewrite: form.get("allow_rewrite") === "on",
            allow_delete: form.get("allow_delete") === "on",
            bypass: r?.bypass ?? [],
            // Set elsewhere, and kept as they are.
            ...(r?.review ? { review: r.review } : {}),
            ...(r?.method ? { method: r.method } : {}),
          },
        };
      }}
    >
      <TextField name="pattern" label={t("Branches")} hint={t("A name such as main, or a pattern such as release/*")} defaultValue={r?.pattern ?? p.repo.default_branch} required mono autoFocus />
      <SelectField
        name="push"
        label={t("Who can push directly")}
        defaultValue={named(r?.push) ? "named" : (r?.push ?? "nobody")}
        options={[...pushes, ...(named(r?.push) ? [["named", t("Those named now")] as [string, string]] : [])].map(([value, name]) => ({ value, name }))}
      />
      <TextField name="checks" label={t("Checks that have to pass")} hint={t("One on each line. They run on exactly what would be on the branch, and nobody can skip them.")} rows={2} defaultValue={r?.checks?.join("\n") ?? ""} mono />
      <TextField name="approvals" label={t("Approvals")} type="number" defaultValue={String(r?.approvals ?? 0)} />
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
      <CheckField name="queue" label={t("Use the merge queue")} hint={t("Changes go in one after the other, each tested together with those before it.")} defaultChecked={r?.queue ?? false} />
      <CheckField name="linear" label={t("No merge commits")} defaultChecked={r?.linear ?? false} />
      <CheckField name="allow_rewrite" label={t("Commits can be taken off the branch")} defaultChecked={r?.allow_rewrite ?? false} />
      <CheckField name="allow_delete" label={t("The branch can be deleted")} defaultChecked={r?.allow_delete ?? false} />
      <CheckField name="report_only" label={t("Only report")} hint={t("Try the rule first: it says what it would have refused, and refuses nothing.")} defaultChecked={r?.report_only ?? false} />
    </FormButton>
  );
}

export function Rules(p: { repo: RepoView }) {
  const { repo } = p;
  const read = useRead("code.rules", { repo: repo.id });
  const say = useSentences();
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
              <section key={x.id}>
                <header>
                  <h2>
                    <span className="mono">{x.pattern}</span> {x.report_only && <Tag tone="wait">{t("Only reports")}</Tag>}
                  </h2>
                  {manages && (
                    <span className="actions">
                      <RuleForm repo={repo} rule={x} />
                      <Act op="code.remove_rule" input={{ repo: repo.id, id: x.id }} label={t("Remove")} />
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
              </section>
            ))}
          </div>
        )}
      </Loaded>
    </RepoPage>
  );
}
