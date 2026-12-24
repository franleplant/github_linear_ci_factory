import type { EvidenceBatch } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { Row, StatusMark, Tag, Time } from "../../ui";

/** How everything went that one tool reported. */
export function BatchStatus(p: { of: EvidenceBatch }) {
  const b = p.of;
  const mark = b.failed ? (["failed", "bad"] as const) : b.undecided ? (["dashed", "wait"] as const) : (["done", "good"] as const);
  const words = b.failed ? plural(b.failed, { one: "{n} failed", other: "{n} failed" }) : b.undecided ? plural(b.undecided, { one: "{n} without a result", other: "{n} without a result" }) : t("All passed");
  return (
    <StatusMark mark={mark[0]} tone={mark[1]}>
      {words}
    </StatusMark>
  );
}

/** What one tool said about one version, as one row of a list. `same`: under the name of that version. */
export function BatchRow(p: { of: EvidenceBatch; repo: string; same?: boolean }) {
  const b = p.of;
  return (
    <Row
      to={`/evidence/r/${p.repo}/results/${b.id}`}
      title={[b.tool, b.version].filter(Boolean).join(" ")}
      lead={p.same ? undefined : <span className="mono muted">{b.commit.slice(0, 7)}</span>}
      meta={
        <>
          {plural(b.results, { one: "{n} result", other: "{n} results" })}
          {!p.same && (
            <>
              , <Time at={b.at} />
            </>
          )}
        </>
      }
      status={
        <>
          {"reported" in b.source && <Tag>{t("Reported")}</Tag>}
          {b.kept_for && <Tag>{t("Kept for good")}</Tag>}
          <BatchStatus of={b} />
        </>
      }
    />
  );
}
