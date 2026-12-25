// Small things several chat screens need.
import { useSyncExternalStore } from "react";
import type { MessageShown } from "../../api/ops.gen";

const TOGETHER = 5 * 60_000;
export const day = (at: number): string => new Date(at).toDateString();
/** Whether a message goes on from the one above, so that who wrote it need not be said again. */
export const sameVoice = (a: MessageShown | undefined, b: MessageShown): boolean =>
  a !== undefined && a.by === b.by && a.client === b.client && a.run === b.run && a.asked_by === b.asked_by && !a.urgent && !b.urgent && b.at - a.at < TOGETHER && day(a.at) === day(b.at) && !b.origin.untrusted === !a.origin.untrusted;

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
