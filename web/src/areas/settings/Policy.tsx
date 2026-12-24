import "../code/code.css";
import { useSearchParams } from "react-router";
import { useRead } from "../../api/client";
import type { PolicyAllows, PolicyRisk } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { By, CheckField, FormButton, Loaded, Notice, Section, SelectField, StatusMark, Tag, TextField, Time } from "../../ui";
import { OneRule, RuleForm, every, words } from "../code/Rules";
import { useIsGuest } from "../workflows/common";
import { SettingsPage } from "./Settings";

type Level = NonNullable<NonNullable<PolicyAllows["agents"]>["level"]>;
const levels: { value: Level; name: string }[] = [
  { value: "manage", name: t("Whatever access they are given") },
  { value: "write", name: t("Change things, and manage nothing") },
  { value: "read", name: t("Only read") },
  { value: "none", name: t("Nothing") },
];
const risks: { value: PolicyRisk; name: string }[] = [
  { value: "high", name: t("Anything") },
  { value: "medium", name: t("No critical code and no workflows") },
  { value: "low", name: t("Only documentation and tests") },
];

/** Unlike the rest, nobody may do this unless a policy says so. */
const openers = (org: boolean): { value: string; name: string }[] => [
  { value: "", name: org ? t("People who can change the code, unless a repository says more") : t("As the organization says, or else people who can change the code") },
  { value: "yes", name: t("People who can only read it too") },
  { value: "no", name: t("Only people who can change the code") },
];

/** Everything a place allows at most. It is saved as a whole, because it is agreed on as a whole. */
function PolicyForm(p: { place: string; now: PolicyAllows | undefined }) {
  const { now, place } = p;
  const org = place === "org";
  const number = (x: FormDataEntryValue | null) => (x ? Number(x) : null);
  return (
    <FormButton
      op="policy.set"
      lasting={t("It takes effect at once, and can be changed again.")}
      label={now ? t("Change") : t("Set policy")}
      editing={`policy:${place}`}
      primary={!now}
      submit={t("Save policy")}
      input={(f) => ({
        place,
        allows: {
          public: f.get("closed") !== "on",
          agents: { level: String(f.get("agents")) as Level, added_by_managers: f.get("managers") === "on" },
          reach: f.get("limited") === "on" ? words(f.get("reach")) : null,
          unattended: { allowed: f.get("people") !== "on", files: number(f.get("files")), lines: number(f.get("lines")), risk: String(f.get("risk")) as PolicyRisk },
          evidence: { first_try: f.get("first") === "on", matches_accepted: f.get("matches") === "on", warnings_accepted: f.get("warnings") === "on", keep_days: number(f.get("days")) },
          readers_open_workbenches: f.get("openers") ? f.get("openers") === "yes" : null,
        },
        reason: String(f.get("reason")),
      })}
    >
      <CheckField name="closed" label={t("Nothing is public")} hint={t("What is public now is open to members only, for as long as this holds.")} defaultChecked={now?.public === false} />
      <SelectField name="agents" label={t("What agents may do at most")} options={levels} defaultValue={now?.agents?.level ?? "manage"} />
      {org && <CheckField name="managers" label={t("Only people who manage the organization add agents")} defaultChecked={now?.agents?.added_by_managers ?? false} />}
      <CheckField name="limited" label={t("Workflows and agents reach only these addresses")} defaultChecked={now?.reach != null} />
      <TextField name="reach" label={t("Addresses")} hint={t("Such as registry.npmjs.org or *.npmjs.org, one on each line. With none, nothing outside can be reached.")} rows={3} mono defaultValue={now?.reach?.join("\n") ?? ""} />
      <CheckField name="people" label={t("Nothing merges without a person")} defaultChecked={now?.unattended?.allowed === false} />
      <SelectField name="risk" label={t("What may merge without a person at most")} options={risks} defaultValue={now?.unattended?.risk ?? "high"} />
      <TextField name="files" type="number" label={t("Most files in such a change")} defaultValue={now?.unattended?.files ? String(now.unattended.files) : ""} />
      <TextField name="lines" type="number" label={t("Most lines in such a change")} defaultValue={now?.unattended?.lines ? String(now.unattended.lines) : ""} />
      <CheckField name="first" label={t("A pass after a retry does not count as evidence")} defaultChecked={now?.evidence?.first_try ?? false} />
      <CheckField name="matches" label={t("Someone accepts that evidence shows what a change claims, before it counts")} defaultChecked={now?.evidence?.matches_accepted ?? false} />
      <CheckField name="warnings" label={t("Someone who did not make the change accepts each weakened check")} defaultChecked={now?.evidence?.warnings_accepted ?? false} />
      <TextField name="days" type="number" label={t("Days to keep evidence at least")} defaultValue={now?.evidence?.keep_days ? String(now.evidence.keep_days) : ""} />
      <SelectField name="openers" label={t("Who may open workbenches")} options={openers(org)} defaultValue={now?.readers_open_workbenches == null ? "" : now.readers_open_workbenches ? "yes" : "no"} />
      <TextField name="reason" label={t("Why")} hint={t("Whoever this stops reads it, so that they can tell what it is for.")} rows={2} required />
    </FormButton>
  );
}

function EveryBranch(p: { yours: boolean }) {
  const read = useRead("code.rules", { repo: every.id });
  return (
    <Section title={t("Branches of every repository")} actions={p.yours && <RuleForm repo={every} />}>
      <p className="muted">{t("These rules hold in every repository, also in those that come later. A repository can add rules of its own to them.")}</p>
      <Loaded read={read} empty={(r) => r.rules.length === 0 && <p>{t("No rules yet.")}</p>}>
        {(r) => (
          <div className="rules">
            {r.rules.map((x) => (
              <OneRule key={x.id} rule={x} repo={every} manages={p.yours} />
            ))}
          </div>
        )}
      </Loaded>
    </Section>
  );
}

export function Policy() {
  const [params] = useSearchParams();
  const place = params.get("in") ?? "org";
  const nothing = useIsGuest() && place === "org";
  const read = useRead("policy.get", { place }, !nothing);
  if (nothing)
    return (
      <SettingsPage at="/settings/policy">
        <Notice title={t("Choose a team or repository above")}>
          <p>{t("Then you see what is allowed there at most. As a guest you do not see the policy of the whole organization.")}</p>
        </Notice>
      </SettingsPage>
    );
  return (
    <SettingsPage at="/settings/policy">
      <Loaded read={read}>
        {(x) => (
          <>
            <Section title={t("What is allowed at most")} actions={x.yours && <PolicyForm key={x.own?.version ?? 0} place={place} now={x.own?.allows} />}>
              {x.holds.length === 0 ? (
                <Notice title={t("Nothing is limited")}>
                  <p>{place === "org" ? t("A policy holds in every repository and team at once. Each of them can be stricter, and none can be looser.") : t("Neither the organization nor this place limits anything.")}</p>
                </Notice>
              ) : (
                <ul className="plain-list" aria-label={t("What holds here")}>
                  {x.holds.map((h) => (
                    <li key={h.says}>
                      <StatusMark mark="done">{h.says}</StatusMark> {h.from !== place && <Tag>{t("From the organization")}</Tag>}
                    </li>
                  ))}
                </ul>
              )}
              {x.own && (
                <p className="muted small">
                  <By of={x.own.set_by} /> <Time at={x.own.set_at} />
                </p>
              )}
              {x.before.length > 0 && (
                <details className="fold">
                  <summary>{plural(x.before.length, { one: "{n} earlier version", other: "{n} earlier versions" })}</summary>
                  <ul className="plain-list">
                    {x.before.map((b) => (
                      <li key={b.version}>
                        <By of={b.set_by} /> <Time at={b.set_at} />
                      </li>
                    ))}
                  </ul>
                </details>
              )}
            </Section>
            {place === "org" && <EveryBranch yours={x.yours} />}
          </>
        )}
      </Loaded>
    </SettingsPage>
  );
}
