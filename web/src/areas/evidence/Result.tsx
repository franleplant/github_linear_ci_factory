// One result: what was checked, how it ended, and what bounds it.
import { TicketPlus } from "lucide-react";
import type { ReactNode } from "react";
import { Link, useNavigate } from "react-router";
import { useAll } from "../../api/client";
import type { CheckShown } from "../../api/ops.gen";
import { list, number, plural, t } from "../../text";
import { FormButton, SelectField, StatusMark, Tag } from "../../ui";
import { Snippet } from "./lines";
import { Steps } from "./Steps";
import { Strength } from "./strength";
import { ended, kinds, named } from "./words";

export function Ended(p: { of: Pick<CheckShown, "ended" | "inconsistent"> }) {
  if (p.of.inconsistent)
    return (
      <StatusMark mark="warn" tone="wait">
        {t("Inconsistent")}
      </StatusMark>
    );
  const [mark, tone] = p.of.ended === "passed" ? (["done", "good"] as const) : p.of.ended === "failed" ? (["failed", "bad"] as const) : (["dashed", "wait"] as const);
  return (
    <StatusMark mark={mark} tone={tone}>
      {ended[p.of.ended]}
    </StatusMark>
  );
}

/** It counted in the merge queue for a version that it does not describe (MQ-2). */
export function Carried(p: { commit: string }) {
  return <Tag>{t("About the change by itself, at {commit}", { commit: p.commit.slice(0, 7) })}</Tag>;
}

/** Its state, tool and origin, in one line. */
export function ResultLine(p: { of: CheckShown; strength?: boolean }) {
  const r = p.of;
  return (
    <div className="result-line">
      <Ended of={r} />
      {p.strength && <Strength strength={r.strength} />}
      <span>
        {kinds[r.kind]}
        {r.tool && (
          <>
            , <bdi>{[r.tool, r.version].filter(Boolean).join(" ")}</bdi>
          </>
        )}
      </span>
      {"reported" in r.source && <Tag long>{r.source.reported.from ? t("Reported from {place}", { place: r.source.reported.from }) : t("Reported")}</Tag>}
      {!r.current && <Tag tone="wait">{t("Out of date")}</Tag>}
      {r.current && r.same_inputs && <Tag>{t("Same inputs as {commit}", { commit: r.commit.slice(0, 7) })}</Tag>}
      {r.carried && <Carried commit={r.commit} />}
      {r.after_retry && <Tag tone="wait">{t("Passed after retry")}</Tag>}
      {r.partial && <Tag tone="wait">{t("Not every case")}</Tag>}
    </div>
  );
}

/** Exactly what was checked, in the tool's own language. */
export function Statement(p: { of: CheckShown }) {
  const said = p.of.says;
  const text = said?.text ?? p.of.statement;
  if (!text) return null;
  return (
    <div className="statement">
      <div className="small muted">
        {t("What was checked")}
        {said?.path && (
          <span className="mono" dir="ltr">
            {said.path}
            {said.line ? `:${said.line}` : ""}
          </span>
        )}
      </div>
      <Snippet text={text} label={t("What was checked")} />
    </div>
  );
}

const assumed = { unproved_step: t("Unproved step"), added_axiom: t("Added axiom"), disabled_check: t("Check turned off"), excluded_cases: t("Cases left out") };

/** What the result covers and what it does not. */
export function Bounds(p: { of: CheckShown }) {
  const r = p.of;
  const looked: ReactNode[] = [];
  if (r.cases != null) looked.push(plural(r.cases, { one: "{n} case", other: "{n} cases" }));
  if (r.states != null) looked.push(plural(r.states, { one: "{n} state", other: "{n} states" }));
  if (r.generated) looked.push(<bdi>{r.generated}</bdi>);
  if (r.seed) looked.push(t("Seed {seed}", { seed: r.seed }));
  const limits = r.limits ?? [];
  if (!looked.length && !limits.length && !r.assumes?.length) return null;
  return (
    <ul className="bounds">
      {looked.length > 0 && (
        <li>
          <span className="muted">{t("Looked at")}</span> {looked.map((x, i) => <span key={i}>{x}</span>)}
        </li>
      )}
      {limits.length > 0 && (
        <li>
          <span className="muted">{t("Within")}</span> {limits.map((x) => <bdi key={x}>{x}</bdi>)}
        </li>
      )}
      {r.assumes?.map((a) => (
        <li key={a.what} className="assumes">
          <StatusMark mark="warn" tone="wait">
            {assumed[a.kind]}
          </StatusMark>
          <span className="mono">{a.what}</span>
        </li>
      ))}
    </ul>
  );
}

/** Opens a ticket with the steps of a failing case. */
export function ToTicket(p: { evidence: string }) {
  const teams = useAll("access.teams", {});
  const go = useNavigate();
  const all = teams.data?.items ?? [];
  if (all.length === 0) return null;
  return (
    <FormButton
      op="evidence.open_ticket"
      label={t("Open ticket")}
      icon={<TicketPlus aria-hidden="true" />}
      input={(f) => ({ evidence: p.evidence, team: String(f.get("team")) })}
      onDone={(o) => go(`/tickets/t/${o.ticket}`)}
    >
      <SelectField name="team" label={t("Team")} tell={t("Whoever can see the team reads the steps, the exact inputs and how to repeat them.")} options={all.map((x) => ({ value: x.scope.slice("team:".length), name: x.name }))} />
    </FormButton>
  );
}

/** Why it failed: the case that breaks it, the findings, or what the tool said. */
export function Failure(p: { of: CheckShown; claim?: string }) {
  const r = p.of;
  const findings = r.findings ?? [];
  if (r.ended === "passed" && findings.length === 0) return null;
  return (
    <div className="failure">
      {r.counterexample && <Steps found={r.counterexample} claim={p.claim} />}
      {r.why && !(r.counterexample?.steps.length && r.why.length < 80) && <Snippet text={r.why} label={t("What the tool said")} />}
      {findings.length > 0 && (
        <ul className="findings">
          {findings.map((f, i) => (
            <li key={i}>
              <StatusMark mark={f.serious ? "failed" : "warn"} tone={f.serious ? "bad" : "wait"}>
                {f.rule}
              </StatusMark>
              <span dir="auto">{f.text}</span>
              {f.place && (
                <span className="mono muted" dir="ltr">
                  {f.place.path}
                  {f.place.line ? `:${f.place.line}` : ""}
                </span>
              )}
            </li>
          ))}
          {(r.all_findings ?? 0) > findings.length && <li className="muted">{t("{shown} of {all} are shown.", { shown: number(findings.length), all: number(r.all_findings ?? 0) })}</li>}
        </ul>
      )}
      {r.ended === "failed" && (
        <div className="evidence-choices">
          <ToTicket evidence={r.id} />
          {r.counterexample?.replay && (
            <details className="fold">
              <summary>{t("As a test that stays")}</summary>
              <Snippet text={r.counterexample.replay} label={t("As a test that stays")} />
            </details>
          )}
        </div>
      )}
    </div>
  );
}

/** A result that belongs to no claim, as one row of a list. */
export function resultRow(o: { id: string; check: string }) {
  const { tool, name } = named(o.check);
  return { to: `/evidence/e/${o.id}`, title: name, tool };
}
export const checkNames = (checks: string[]): string => list(checks.map((c) => named(c).name));
export function CheckLink(p: { id: string; check: string }) {
  return <Link to={`/evidence/e/${p.id}`}>{named(p.check).name}</Link>;
}
