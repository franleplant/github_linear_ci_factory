/**
 * How sure something is, in one glance: from a hollow bubble, which is only said, to a full pearl,
 * which is proved. One that is `broken` was shown not to hold. Always beside words that say the
 * same, so screen readers skip it.
 */
export function Pearl(p: { solid: number; broken?: boolean | undefined }) {
  return <i className="pearl" aria-hidden="true" data-broken={p.broken} style={{ "--solid": Math.min(1, Math.max(0, p.solid)) } as React.CSSProperties} />;
}

/** The parts of something, side by side. `label` says in words how many of them hold. */
export function Pearls(p: { label: string; parts: { id: string; solid: number; broken?: boolean | undefined }[] }) {
  return (
    <span className="pearls" role="img" aria-label={p.label}>
      {p.parts.map((x) => (
        <Pearl key={x.id} solid={x.solid} broken={x.broken} />
      ))}
    </span>
  );
}
