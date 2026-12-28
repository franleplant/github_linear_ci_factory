import { useRead } from "../../api/client";
import { number, plural } from "../../text";

/** How many notifications there are, as many as the list has rows. */
export function Badge() {
  const n = useRead("inbox.count", {}).data?.rows ?? 0;
  if (n === 0) return null;
  return (
    <span className="badge" title={plural(n, { one: "{n} notification", other: "{n} notifications" })}>
      {n >= 100 ? `${number(99)}+` : number(n)}
    </span>
  );
}
