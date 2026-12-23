import { useRead } from "../../api/client";
import { number, plural } from "../../text";

/** How much needs someone now, beside its name in the menu. */
export function Badge() {
  const n = useRead("home.count", {}).data?.needs ?? 0;
  if (n === 0) return null;
  return (
    <span className="badge" title={plural(n, { one: "{n} thing needs you", other: "{n} things need you" })}>
      {n >= 100 ? `${number(99)}+` : number(n)}
    </span>
  );
}
