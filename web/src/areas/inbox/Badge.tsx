import { useRead } from "../../api/client";
import { number, plural } from "../../text";

/** How much is in the inbox, beside its name in the menu. */
export function Badge() {
  const n = useRead("inbox.count", {}).data?.open ?? 0;
  if (n === 0) return null;
  return (
    <span className="badge" title={plural(n, { one: "{n} item in your inbox", other: "{n} items in your inbox" })}>
      {n >= 100 ? `${number(99)}+` : number(n)}
    </span>
  );
}
