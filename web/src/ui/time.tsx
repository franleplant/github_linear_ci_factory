import { useSyncExternalStore } from "react";
import { age, clock, duration, fullTime, relative, shortDate } from "../text";

// One clock for every time on the page.
let now = Date.now();
const listeners = new Set<() => void>();
setInterval(() => {
  now = Date.now();
  for (const l of listeners) l();
}, 15_000);
export const useNow = (): number =>
  useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
    () => now,
  );

/** A moment, as how long ago. The exact time in the reader's own zone is in its title. */
export function Time(p: { at: number; style?: "relative" | "clock" | "age" }) {
  const at = useNow();
  const then = Math.max(at, Math.min(Date.now(), p.at));
  return (
    <time dateTime={new Date(p.at).toISOString()} title={fullTime(p.at)}>
      {p.style === "clock" ? clock(p.at) : p.style === "age" ? age(p.at, then) : relative(p.at, then)}
    </time>
  );
}

/** How long something took, such as 1 h 20 min. */
export const Lasting = (p: { ms: number }) => <time dateTime={`PT${Math.round(p.ms / 1000)}S`}>{duration(p.ms)}</time>;

/** A day of the calendar, `YYYY-MM-DD`, which is the same one wherever the reader is. */
export function Day(p: { day: string }) {
  return <time dateTime={p.day}>{shortDate(new Date(`${p.day}T12:00:00`).getTime())}</time>;
}
