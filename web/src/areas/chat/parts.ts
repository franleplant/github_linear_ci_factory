// Small things several chat screens need.
import { useSyncExternalStore } from "react";

/** The beginning of a message, for a line that links to it: without marks, and with only the short part of a reference. */
export function excerpt(text: string, most = 80): string {
  const line = (text.split("\n").find((l) => l.trim())?.trim() ?? "").replace(/^(#+|>|[-*]) |\*\*|`/g, "").replace(/\b[a-z]+:([a-z0-9]+)\b/g, "$1");
  return [...line].length > most ? `${[...line].slice(0, most - 1).join("").trimEnd()}…` : line;
}

export function useMedia(query: string): boolean {
  return useSyncExternalStore(
    (l) => {
      const m = matchMedia(query);
      m.addEventListener("change", l);
      return () => m.removeEventListener("change", l);
    },
    () => matchMedia(query).matches,
  );
}
/** One pane at a time, as on a phone. */
export const useNarrow = (): boolean => useMedia("(max-width: 720px)");
/** Too narrow for a thread beside its channel. */
export const useSnug = (): boolean => useMedia("(max-width: 1160px)");
