import type { ClaimStanding, EvidenceStrength } from "../../api/ops.gen";
import { t } from "../../text";
import { strengths } from "./words";

const BODY = "M3 5h10v4.500L8 19.500 3 9.500z";
/** Half the width of the weight at a height. */
const half = (y: number): number => (y <= 9.5 ? 5 : (5 * (19.5 - y)) / 10);
const hatch = (step: number, width: number) =>
  Array.from({ length: Math.ceil(13 / step) }, (_, i) => 6 + i * step)
    .filter((y) => y < 18)
    .map((y) => <path key={y} d={`M${8 - half(y)} ${y}h${2 * half(y)}`} strokeWidth={width} />);

const inside: Record<EvidenceStrength, React.ReactNode> = {
  proved: <path d={BODY} fill="currentColor" />,
  checked_within_limits: <>{hatch(2.4, 1.5)}</>,
  tested: <>{hatch(3.6, 1)}</>,
  demonstrated: null,
  reviewed: null,
  asserted: null,
};

/**
 * The weight on the line. The stronger the evidence, the more solid it is, and one that current
 * evidence contradicts is broken. Always beside a word.
 */
export function Weight(p: { strength: EvidenceStrength; failing?: boolean }) {
  const thin = p.strength === "reviewed" || p.strength === "asserted";
  return (
    <svg className="weight" viewBox="0 0 16 21" data-failing={p.failing} aria-hidden="true" fill="none" stroke="currentColor">
      <path d="M8 0v3M6 3.500h4" strokeWidth="1.5" />
      {p.failing ? (
        <>
          <path d="M3 5h10v4.500l-1.500 3-3-2-2 3-2.500-1.500L3 9.500z" fill="currentColor" stroke="none" />
          <path d="M5.500 15.500l1.500-2 1.500 1.500 2-2L8 19.500z" fill="currentColor" stroke="none" />
        </>
      ) : (
        <>
          {inside[p.strength]}
          <path d={BODY} strokeWidth={thin ? 1 : 1.6} strokeLinejoin="round" strokeDasharray={p.strength === "asserted" ? "2 1.800" : undefined} />
        </>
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

/** What is said of a claim, in a few words. `plain` where its weight already hangs beside it. */
export function Headline(p: { standing: ClaimStanding; plain?: boolean }) {
  const s = p.standing;
  return (
    <span className="headline">
      <Strength strength={s.strength} failing={s.failing} plain={p.plain} />
      {s.supported && !s.matched && <span className="muted">{t("Match not reviewed")}</span>}
    </span>
  );
}
