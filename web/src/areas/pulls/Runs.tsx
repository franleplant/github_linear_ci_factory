// Checks, on exactly what would land.
import { Link } from "react-router";
import { useRead } from "../../api/client";
import { plural, t } from "../../text";
import { Act, Loaded, Notice, Reference, Row, Rows, Section, StatusMark, Tag, Time } from "../../ui";
import { HandOver, Requests } from "./Requests";
import { isFinished } from "./state";
import type { Detail } from "./types";

const states = {
  waiting: ["paused", "wait", t("Has not settled yet")],
  passed: ["done", "good", t("Passed")],
  failed: ["failed", "bad", t("Failed")],
} as const;

export function Runs(p: { detail: Detail }) {
  const { pull: x } = p.detail;
  const read = useRead("pulls.checks", { pull: x.id });
  return (
    <>
      <Section title={t("Checks")} actions={!isFinished(x) && <Act op="pulls.try_merge" input={{ pull: x.id }} />}>
        <p className="muted">
          {x.landed
            ? t("On exactly the files that merged.")
            : t("On exactly the files that {branch} would have after merging this. When either side changes, they run again.", { branch: x.into })}
        </p>
        <Loaded
          read={read}
          empty={(c) =>
            c.checks.length === 0 && (
              <Notice title={t("No checks")}>
                <p>{c.tree ? t("No check has run on this, and no rule of the branch asks for one.") : t("The two branches do not go together, so there is nothing to run checks on. Settle the conflicts first.")}</p>
              </Notice>
            )
          }
        >
          {(c) => (
            <Rows label={t("Checks")}>
              {c.checks.map((k) => {
                const [mark, tone, name] = states[k.state];
                return (
                  <Row
                    key={k.check}
                    title={k.check}
                    meta={
                      <span className="pull-meta">
                        {k.required && <Tag>{t("Required")}</Tag>}
                        {k.run && <Reference subject={`run:${k.run}`} plain />}
                        {k.at != null && <Time at={k.at} />}
                      </span>
                    }
                    status={
                      <StatusMark mark={mark} tone={tone}>
                        {name}
                      </StatusMark>
                    }
                    actions={k.state === "failed" && !isFinished(x) && <HandOver pull={x.id} about={{ check: k.check }} />}
                  />
                );
              })}
            </Rows>
          )}
        </Loaded>
      </Section>
      <Requests pull={x.id} />
    </>
  );
}

/** Why one run failed, in the words of its step, and where the rest is. */
export function WhyOne(p: { check: string; run: string }) {
  const why = useRead("runs.explain", { run: p.run }).data?.causes[0];
  return (
    <>
      <span className="mono">{p.check}</span> <Link to={`/workflows/run/${p.run}`}>{t("Open the run")}</Link>
      {why?.text && (
        <pre className="check-says" dir="auto">
          {why.text.trim().split("\n").slice(-LINES).join("\n")}
        </pre>
      )}
    </>
  );
}
/** What went wrong is nearly always in the last lines. */
const LINES = 8;

/** Checks that failed although no rule asks for them. Nothing stops the merge, so whoever merges has to see it (PR-4). */
export function FailedUnasked(p: { detail: Detail }) {
  const { failing, pull, access } = p.detail;
  const manages = access === "manage";
  const repo = useRead("code.repository", { repo: pull.repo }, manages && failing.length > 0).data?.name;
  if (failing.length === 0) return null;
  return (
    <section className="needed-first">
      <h2>{plural(failing.length, { one: "A check failed, and no rule asks for it", other: "{n} checks failed, and no rule asks for them" })}</h2>
      <WhyFailed pull={pull.id} checks={failing} />
      <div className="actions">
        {failing.length === 1 && <HandOver pull={pull.id} about={{ check: failing[0] ?? "" }} />}
        {repo && (
          <Link className="button" to={`/code/${encodeURIComponent(repo)}/rules?${new URLSearchParams(failing.map((c) => ["check", c]))}`}>
            {t("Make it a rule that this passes")}
          </Link>
        )}
      </div>
    </section>
  );
}

/** The checks that stop it, each with why. One that another service reported has no run here. */
export function WhyFailed(p: { pull: number; checks: string[] }) {
  const all = useRead("pulls.checks", { pull: p.pull }).data?.checks;
  return (
    <ul className="about">
      {p.checks.map((check) => {
        const run = all?.find((c) => c.check === check)?.run;
        return <li key={check}>{run ? <WhyOne check={check} run={run} /> : <span className="mono">{check}</span>}</li>;
      })}
    </ul>
  );
}
