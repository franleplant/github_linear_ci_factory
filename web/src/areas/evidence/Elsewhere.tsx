// Evidence on the pages of other objects, with the same parts as on its own (EV-24).
import { Link } from "react-router";
import { useRead } from "../../api/client";
import type { ClaimsOfChange } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { Reference, Rows, Section } from "../../ui";
import { BatchRow } from "./Batch";
import { Headline, Weight } from "./strength";
import { summary } from "./words";
import "./evidence.css";

const KNOWN = ["run:", "ticket:", "deployment:", "preview:", "release:"];
/** With more pull requests than this, what each one claims is folded away under its sentence. */
const FEW = 3;

/** What a run produced, or how claims stand on each pull request that is behind an object. */
export function EvidenceElsewhere(p: { subject: string }) {
  const known = KNOWN.some((k) => p.subject.startsWith(k));
  const { data } = useRead("evidence.about", { of: p.subject }, known);
  // A ticket shows only where its criteria stand. Elsewhere, a change without claims says so.
  const changes = data?.changes.filter((c) => c.claims.length > 0 || !p.subject.startsWith("ticket:")) ?? [];
  const reports = data?.reports ?? [];
  if (changes.length + reports.length === 0) return null;
  const ticket = p.subject.startsWith("ticket:");
  // Its page lists what it brings, so here it is enough to know how much of that says what it should do.
  const claiming = changes.filter((c) => c.claims.length > 0).length;
  const deployed = p.subject.startsWith("deployment:") && t("{n} of {all} changes say what they should do", { n: claiming, all: changes.length });
  // Its criteria and its pull requests stand above, so one line is enough until someone wants to know more.
  const all = changes.flatMap((c) => c.claims);
  return (
    <Section title={t("Evidence")} folded={ticket || (deployed !== false && (changes.length > FEW || claiming === 0))} note={ticket ? all.length > 0 && summary(all) : (changes.length > FEW || claiming === 0) && deployed}>
      {reports.length > 0 && (
        <Rows label={t("What its tools said")}>
          {reports.map((b) => (
            <BatchRow key={b.id} of={b} repo={b.repo} />
          ))}
        </Rows>
      )}
      {changes.map((c) => (
        <div key={c.on} className="shown-by">
          <Reference subject={c.on} />
          {changes.length <= FEW || c.claims.length === 0 ? (
            <>
              {!ticket && <p>{summary(c.claims, c.claims_not_shown)}</p>}
              {c.claims.length > 0 && <Claims of={c} />}
            </>
          ) : (
            <details className="more-evidence">
              <summary>{summary(c.claims, c.claims_not_shown)}</summary>
              <Claims of={c} />
            </details>
          )}
        </div>
      ))}
      {(data?.changes_not_shown ?? 0) > 0 && <p className="muted">{plural(data?.changes_not_shown ?? 0, { one: "{n} more pull request is in it. Its evidence is on its own page.", other: "{n} more pull requests are in it. Their evidence is on their own pages." })}</p>}
    </Section>
  );
}

function Claims(p: { of: ClaimsOfChange }) {
  return (
    <ul>
      {p.of.claims.map((x) => (
        <li key={x.claim.id}>
          <Weight strength={x.standing.strength} failing={x.standing.failing} />
          <Link to={`/at/${p.of.on}#claim:${x.claim.id}`} dir="auto">
            {x.claim.text}
          </Link>
          <Headline standing={x.standing} plain />
        </li>
      ))}
    </ul>
  );
}
