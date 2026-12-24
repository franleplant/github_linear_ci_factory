// The tests that stop a change, and who stands behind each (FAC-28).
import { Link } from "react-router";
import { useRead } from "../../api/client";
import type { TestThatStops } from "../../api/ops.gen";
import { fromServer, plural, rich, t } from "../../text";
import { By, FormButton, Reference, TextField } from "../../ui";
import "./evidence.css";

function Test(p: { on: string; repo: string; test: TestThatStops }) {
  const { check, why, path, line, wrote, claims, behind } = p.test;
  return (
    <li>
      <p className="mono">{path ? <Link to={`/code/${encodeURIComponent(p.repo)}/files/${path.split("/").map(encodeURIComponent).join("/")}${line ? `#L${line}` : ""}`}>{check}</Link> : check}</p>
      {why && (
        <p className="muted" dir="auto">
          {why.length > 300 ? `${why.slice(0, 300)}…` : why}
        </p>
      )}
      {wrote && !wrote.here && (
        <p>{wrote.change && wrote.by ? rich("Added by {who} with {change}", { who: <By of={wrote.by} />, change: <Reference subject={wrote.change} /> }) : t("Added by {name} in commit {commit}", { name: wrote.name, commit: wrote.commit.slice(0, 8) })}</p>
      )}
      {claims.map((c) => (
        <p key={c.claim}>
          {c.accepted_by ? rich("It is for “{claim}”, which {who} accepted", { claim: <bdi>{c.text}</bdi>, who: <By of={c.accepted_by} /> }) : rich("It is for “{claim}”", { claim: <bdi>{c.text}</bdi> })}
        </p>
      ))}
      <p className="muted">{fromServer(behind)}</p>
      <FormButton op="evidence.question_test" input={(form) => ({ on: p.on, check, text: String(form.get("text")) })}>
        <p>{wrote?.change && !wrote.here ? rich("It is asked on {change}, where whoever added it reads it.", { change: <Reference subject={wrote.change} /> }) : t("It is asked here, on this pull request.")}</p>
        <TextField name="text" label={t("Why should it not stop this, or what is unclear?")} required autoFocus rows={3} />
      </FormButton>
    </li>
  );
}

export function FailingTests(p: { on: string; repo: string }) {
  const found = useRead("evidence.failing_tests", { on: p.on }).data;
  if (!found || found.tests.length === 0) return null;
  return (
    <details className="evidence-stopping">
      <summary>{plural(found.tests.length + found.more, { one: "Which test, and who stands behind it", other: "Which {n} tests, and who stands behind them" })}</summary>
      <ul>
        {found.tests.map((x) => (
          <Test key={x.check} on={p.on} repo={p.repo} test={x} />
        ))}
        {found.more > 0 && <li className="muted">{t("and {n} more", { n: found.more })}</li>}
      </ul>
    </details>
  );
}
