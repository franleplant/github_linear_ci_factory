// Evidence on the pages of other objects, with the same parts as on its own (EV-24).
import { Link } from "react-router";
import { useRead } from "../../api/client";
import { t } from "../../text";
import { Reference, Rows, Section } from "../../ui";
import { BatchRow } from "./Batch";
import { Headline, Weight } from "./strength";
import "./evidence.css";

/** What a run produced, or how what a ticket asks for stands on each pull request that addresses it. */
export function EvidenceElsewhere(p: { subject: string }) {
  const known = p.subject.startsWith("run:") || p.subject.startsWith("ticket:");
  const { data } = useRead("evidence.about", { of: p.subject }, known);
  const changes = data?.changes.filter((c) => c.claims.length > 0) ?? [];
  const reports = data?.reports ?? [];
  if (changes.length + reports.length === 0) return null;
  return (
    <Section title={t("Evidence")}>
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
          <ul>
            {c.claims.map((x) => (
              <li key={x.claim.id}>
                <Weight strength={x.standing.strength} failing={x.standing.failing} />
                <Link to={`/at/${c.on}#claim:${x.claim.id}`} dir="auto">
                  {x.claim.text}
                </Link>
                <Headline standing={x.standing} plain />
              </li>
            ))}
          </ul>
        </div>
      ))}
    </Section>
  );
}
