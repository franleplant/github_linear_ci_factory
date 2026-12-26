import type { ClaimStanding, EvidenceStrength } from "../../api/ops.gen";
import { t } from "../../text";
import { levels, strengths } from "./words";

/**
 * Five small ticks, as many of them filled as the evidence is strong. A cross where current evidence
 * contradicts the claim. Always beside a word.
 */
export function Weight(p: { strength: EvidenceStrength; failing?: boolean }) {
  const full = levels.indexOf(p.strength) + 1;
  return (
    <svg className="weight" viewBox="0 0 23 12" data-failing={p.failing} aria-hidden="true">
      {p.failing ? (
        <path d="M7 1.500l9 9M16 1.500l-9 9" stroke="currentColor" strokeWidth="2" />
      ) : (
        levels.map((l, i) => <rect key={l} x={i * 5} y="1" width="3" height="10" rx="1" fill={i < full ? "currentColor" : "var(--rim)"} />)
      )}
    </svg>
  );
}

export function Strength(p: { strength: EvidenceStrength; failing?: boolean; plain?: boolean | undefined }) {
  return (
    <span className="strength" data-failing={p.failing}>
      {!p.plain && <Weight strength={p.strength} failing={p.failing ?? false} />}
      {p.failing ? t("Failing") : strengths[p.strength]}
    </span>
  );
}

/** What is said of a claim, in a few words. `plain` leaves out the ticks. */
export function Headline(p: { standing: ClaimStanding; plain?: boolean; /** Its tests pass without the change too. */ idle?: boolean | undefined; trying?: boolean | undefined }) {
  const s = p.standing;
  return (
    <span className="headline">
      <Strength strength={s.strength} failing={s.failing} plain={p.plain} />
      {s.strength === "asserted" && !s.failing && <span className="muted">{t("Nothing shows this")}</span>}
      {p.idle ? (
        <span className="muted" data-tone="wait">
          {t("Passes without the change")}
        </span>
      ) : p.trying ? (
        <span className="muted">{t("Being tried")}</span>
      ) : (
        s.supported && !s.matched && <span className="muted">{t("Nobody checked that it fits")}</span>
      )}
    </span>
  );
}
