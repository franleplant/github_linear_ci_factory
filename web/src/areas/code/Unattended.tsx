// Merging with no person involved: what a policy lets through, what it would have done so far, and
// what it means to turn it on (FAC-25).
import { Plus } from "lucide-react";
import type { ChangeRisk, RepoView, Strength, UnattendedPolicy, UnattendedRule } from "../../api/ops.gen";
import { useRead } from "../../api/client";
import { fromServer, list, number, plural, t } from "../../text";
import { CheckField, FormButton, Loaded, Reference, SelectField, StatusMark, SubjectName, Tag, TextField, keyOf, subjectFrom, useSubjects } from "../../ui";
import { strengths, words } from "./Rules";

const risks: [ChangeRisk, string][] = [
  ["low", t("Low: only documentation and tests")],
  ["medium", t("Medium: code and settings too")],
];

/** What it lets through, one sentence for each limit. */
function limits(p: UnattendedRule): string[] {
  const out = [p.risk === "low" || !p.risk ? t("Only changes to documentation and tests.") : t("Changes to code and settings too.")];
  if (p.paths?.length) out.push(t("Only in {paths}.", { paths: list(p.paths) }));
  if (p.except?.length) out.push(t("Never in {paths}.", { paths: list(p.except) }));
  if (p.files != null) out.push(plural(p.files, { one: "At most {n} file.", other: "At most {n} files." }));
  if (p.lines != null) out.push(plural(p.lines, { one: "At most {n} line added or removed.", other: "At most {n} lines added or removed." }));
  for (const e of p.evidence ?? []) out.push(t("With evidence of this strength or more: {level}.", { level: strengths.find(([s]) => s === e.at_least)?.[1] ?? e.at_least }));
  const days = p.record?.days ?? 0;
  if (p.record?.reverted != null) out.push(plural(p.record.reverted, { one: "Not for an agent after {n} change taken back within {days} days.", other: "Not for an agent after {n} changes taken back within {days} days." }, { days: number(days) }));
  if (p.record?.disliked != null) out.push(plural(p.record.disliked, { one: "Not for an agent after {n} result that a person would not have accepted within {days} days.", other: "Not for an agent after {n} results that people would not have accepted within {days} days." }, { days: number(days) }));
  if (p.record?.changed === "holds") out.push(t("Also for an agent that changed, until a person has looked."));
  if (p.allow_untrusted) out.push(t("Also when it comes from someone without write access."));
  return out;
}

function PolicyForm(p: { repo: RepoView; policy?: UnattendedPolicy }) {
  const x = p.policy;
  const subjects = useSubjects({ agents: true, teams: true });
  const authors = x?.authors ?? [];
  const amount = (v: FormDataEntryValue | null) => (String(v ?? "").trim() ? Number(v) : null);
  return (
    <FormButton
      op="pulls.set_unattended"
      label={x ? t("Change") : t("Add a policy")}
      editing={x && `unattended_policy:${x.id}`}
      {...(x ? {} : { icon: <Plus aria-hidden="true" /> })}
      submit={x ? t("Save policy") : t("Try it")}
      input={(form) => {
        const strength = String(form.get("strength"));
        const author = String(form.get("author"));
        return {
          repo: p.repo.id,
          id: x?.id ?? null,
          policy: {
            pattern: String(form.get("pattern")).trim(),
            // A new one only reports, until someone has seen what it would do.
            mode: x?.mode ?? "report",
            risk: String(form.get("risk")) as ChangeRisk,
            paths: words(form.get("paths")),
            except: words(form.get("except")),
            files: amount(form.get("files")),
            lines: amount(form.get("lines")),
            authors: author === "" ? [] : author === "those" ? authors : [subjectFrom(author)],
            evidence: strength ? [{ at_least: strength as Strength, paths: [] }] : [],
            record: {
              reverted: amount(form.get("reverted")),
              disliked: amount(form.get("disliked")),
              days: amount(form.get("days")) ?? 0,
              changed: form.get("changed") === "holds" ? "holds" : "waits",
            },
            allow_untrusted: form.get("allow_untrusted") === "on",
          },
          reason: String(form.get("reason")),
        };
      }}
    >
      <TextField name="pattern" label={t("Branches")} hint={t("A name such as main, or a pattern such as release/*")} defaultValue={x?.pattern ?? p.repo.default_branch} required mono autoFocus />
      <SelectField name="risk" label={t("Risk")} defaultValue={x?.risk ?? "low"} options={risks.map(([value, name]) => ({ value, name }))} />
      <SelectField
        name="author"
        label={t("Opened by")}
        defaultValue={authors.length === 0 ? "" : authors.length === 1 && authors[0] ? keyOf(authors[0]) : "those"}
        options={[{ value: "", name: t("Anyone") }, ...(authors.length > 1 ? [{ value: "those", name: t("Those named now") }] : []), ...subjects]}
      />
      <TextField name="paths" label={t("Only in")} hint={t("Patterns such as docs/**, one on each line. Everywhere, if empty.")} rows={2} defaultValue={x?.paths?.join("\n") ?? ""} mono />
      <TextField name="except" label={t("Never in")} rows={1} defaultValue={x?.except?.join("\n") ?? ""} mono />
      <TextField name="files" label={t("Most files")} type="number" defaultValue={String(x?.files ?? (x ? "" : 10))} />
      <TextField name="lines" label={t("Most lines added or removed")} type="number" defaultValue={String(x?.lines ?? (x ? "" : 200))} />
      <SelectField name="strength" label={t("Evidence")} defaultValue={x?.evidence?.[0]?.at_least ?? ""} options={[{ value: "", name: t("What the branch asks for") }, ...strengths.map(([value, name]) => ({ value, name }))]} />
      <TextField name="reverted" label={t("Not for an agent after this many changes taken back")} hint={t("It gets this back only from a person. Never, if empty.")} type="number" min={1} defaultValue={String(x ? (x.record?.reverted ?? "") : 2)} />
      <TextField name="disliked" label={t("Or this many that a person would not have accepted")} type="number" min={1} defaultValue={String(x ? (x.record?.disliked ?? "") : 2)} />
      <TextField name="days" label={t("Within this many days")} type="number" min={1} max={365} defaultValue={String(x?.record?.days || 7)} />
      <SelectField
        name="changed"
        label={t("When the model, instructions or tools of an agent change")}
        defaultValue={x?.record?.changed ?? "waits"}
        options={[
          { value: "waits", name: t("Its changes wait until a person agrees again") },
          { value: "holds", name: t("It goes on until a person has looked") },
        ]}
      />
      <CheckField name="allow_untrusted" label={t("Let in what comes from outside")} hint={t("Code from people without write access then merges unread, and runs with the secrets of this branch.")} defaultChecked={x?.allow_untrusted ?? false} />
      <TextField name="reason" label={t("Why")} hint={t("Whoever this stops reads it, so that they can tell what it is for.")} rows={2} required />
    </FormButton>
  );
}

function limitsOf(x: UnattendedPolicy): UnattendedRule {
  const { id: _id, repo: _repo, version: _version, set_by: _by, set_at: _at, removed: _removed, ...rule } = x;
  return rule;
}

/** What it would have done with what merged lately, and what turning it on means. */
function SoFar(p: { repo: RepoView; policy: UnattendedPolicy; manages: boolean }) {
  const rule = limitsOf(p.policy);
  const read = useRead("pulls.try_unattended", { repo: p.repo.id, policy: rule });
  const on = p.policy.mode === "on";
  return (
    <Loaded read={read}>
      {(x) => (
        <div className="so-far">
          <p>
            {x.past.length === 0
              ? t("Nothing has merged into these branches yet, so there is nothing to try it on.")
              : plural(x.past.length, { one: "Of the last pull request that merged, {would} would have merged by itself.", other: "Of the last {n} pull requests that merged, {would} would have merged by themselves." }, { would: number(x.would) })}{" "}
            {x.reverted > 0 && <StatusMark mark="warn" tone="bad">{plural(x.reverted, { one: "{n} of those was taken back later.", other: "{n} of those were taken back later." })}</StatusMark>}
          </p>
          {x.past.length > 0 && (
            <details>
              <summary>{t("Each of them")}</summary>
              <ul>
                {x.past.map((one) => (
                  <li key={one.pull}>
                    <Reference subject={`pull:${one.pull}`} /> {one.would ? <StatusMark mark="done" tone="good">{t("By itself")}</StatusMark> : <StatusMark mark="empty">{one.why_not.map((w) => fromServer(w.text)).join(" ")}</StatusMark>}
                    {one.reverted && <Tag tone="bad">{t("Taken back later")}</Tag>}
                  </li>
                ))}
              </ul>
            </details>
          )}
          <h4>{on ? t("What this means") : t("What turning it on means")}</h4>
          <ul>
            {x.consequences.map((c) => (
              <li key={c}>{fromServer(c)}</li>
            ))}
          </ul>
          {p.manages && !on && (
            <FormButton op="pulls.set_unattended" editing={`unattended_policy:${p.policy.id}`} primary label={t("Turn on")} submit={t("Turn on")} input={(form) => ({ repo: p.repo.id, id: p.policy.id, policy: { ...rule, mode: "on" }, reason: String(form.get("reason")) })}>
              <p>{t("Open pull requests that it covers merge at once, and what merged stays. You can go back to only reporting at any time.")}</p>
              <TextField name="reason" label={t("Why")} hint={t("Whoever this stops reads it, so that they can tell what it is for.")} rows={2} required autoFocus />
            </FormButton>
          )}
        </div>
      )}
    </Loaded>
  );
}

export function Unattended(p: { repo: RepoView }) {
  const read = useRead("pulls.unattended", { repo: p.repo.id });
  return (
    <section className="unattended" aria-label={t("Merging without a person")}>
      <header>
        <h2>{t("Merging without a person")}</h2>
        {read.data?.can_manage && <PolicyForm repo={p.repo} />}
      </header>
      <p>{t("Every merge waits for someone to ask for it, unless a policy here does. A policy takes away nothing that the rules above ask for.")}</p>
      <Loaded read={read}>
        {(x) => (
          <div className="rules">
            {x.items.map((one) => (
              <section key={one.id}>
                <header>
                  <h3>
                    <span className="mono">{one.pattern}</span> <Tag tone={one.mode === "on" ? "good" : "wait"}>{one.mode === "on" ? t("On") : t("Only reports")}</Tag>
                  </h3>
                  {x.can_manage && (
                    <span className="actions">
                      {one.mode === "on" && (
                        <FormButton op="pulls.set_unattended" editing={`unattended_policy:${one.id}`} label={t("Only report")} submit={t("Only report")} input={(form) => ({ repo: p.repo.id, id: one.id, policy: { ...limitsOf(one), mode: "report" }, reason: String(form.get("reason")) })}>
                          <TextField name="reason" label={t("Why")} rows={2} required autoFocus />
                        </FormButton>
                      )}
                      <PolicyForm repo={p.repo} policy={one} />
                      <FormButton op="pulls.remove_unattended" label={t("Remove")} submit={t("Remove")} input={(form) => ({ repo: p.repo.id, id: one.id, reason: String(form.get("reason")) })}>
                        <TextField name="reason" label={t("Why is it not needed any more?")} rows={2} required autoFocus />
                      </FormButton>
                    </span>
                  )}
                </header>
                <ul>
                  {limits(one).map((line) => (
                    <li key={line}>
                      <StatusMark mark={one.mode === "on" ? "done" : "dashed"}>{line}</StatusMark>
                    </li>
                  ))}
                  {(one.authors ?? []).length > 0 && (
                    <li>
                      <StatusMark mark={one.mode === "on" ? "done" : "dashed"}>
                        {t("Opened by")}{" "}
                        {one.authors?.map((s) => (
                          <SubjectName key={keyOf(s)} subject={s} />
                        ))}
                      </StatusMark>
                    </li>
                  )}
                </ul>
                <SoFar repo={p.repo} policy={one} manages={x.can_manage} />
              </section>
            ))}
          </div>
        )}
      </Loaded>
    </section>
  );
}
