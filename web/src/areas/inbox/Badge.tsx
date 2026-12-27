import { useRead } from "../../api/client";
import { number, plural } from "../../text";

/** How much is in the inbox, as many as it has rows, beside its name in the menu. */
export function Badge() {
  const n = useRead("inbox.count", {}).data?.rows ?? 0;
  if (n === 0) return null;
  return (
    <span className="badge" title={plural(n, { one: "{n} thing in your inbox", other: "{n} things in your inbox" })}>
      {n >= 100 ? `${number(99)}+` : number(n)}
    </span>
  );
}
