/** A plumb line. It hangs still while everything is current, and swings while it is not. */
export function PlumbMark(p: { swinging?: boolean }) {
  return (
    <svg className="mark" data-swinging={p.swinging} viewBox="0 0 20 28" aria-hidden="true">
      <path d="M4 1.500h12" stroke="currentColor" strokeWidth="2" />
      <g className="bob">
        <path d="M10 2v13" stroke="currentColor" strokeWidth="1.3" />
        <path d="M6.500 14.500h7v4.200L10 26.500l-3.500-7.800z" fill="var(--chalk)" />
      </g>
    </svg>
  );
}
