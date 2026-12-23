/** A pearl on a line. It hangs still while everything is current, and swings while it is not. */
export function PlumbMark(p: { swinging?: boolean }) {
  return (
    <span className="mark" data-swinging={p.swinging} aria-hidden="true">
      <span className="bob" />
    </span>
  );
}
