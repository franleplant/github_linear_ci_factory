// Choices about this screen, kept in this browser.
import { useSyncExternalStore } from "react";

export type Prefs = {
  theme: "system" | "light" | "dark";
  language: string;
  /** Shortcuts of one letter can get in the way of speech input, so they can be turned off (WCAG 2.1.4). */
  letterKeys: boolean;
  /** What a page keeps one click away is open from the start. */
  full: boolean;
  /** Whether the details of objects are open, as they were left. */
  details: boolean;
  /** Changed code: both versions side by side, without lines where only spaces changed, by path. */
  split: boolean;
  ignoreSpace: boolean;
  byPath: boolean;
  /** Parts of the list of conversations that are closed: identifiers of sections. */
  closed: string[];
  /** The team whose tickets were looked at last. */
  team: string;
};
const start: Prefs = { theme: "system", language: "en", letterKeys: true, full: false, details: false, split: false, ignoreSpace: false, byPath: false, closed: [], team: "" };

function read(): Prefs {
  try {
    return { ...start, ...(JSON.parse(localStorage.getItem("prefs") ?? "{}") as Partial<Prefs>) };
  } catch {
    return start;
  }
}
let now = read();
const listeners = new Set<() => void>();

function apply(): void {
  if (now.theme === "system") delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = now.theme;
}
apply();
addEventListener("storage", (e) => {
  if (e.key !== "prefs") return;
  now = read();
  apply();
  for (const l of listeners) l();
});

export const prefs = (): Prefs => now;
export function setPrefs(change: Partial<Prefs>): void {
  now = { ...now, ...change };
  localStorage.setItem("prefs", JSON.stringify(now));
  apply();
  for (const l of listeners) l();
  if (change.language) location.reload();
}
export const usePrefs = (): Prefs =>
  useSyncExternalStore((l) => {
    listeners.add(l);
    return () => listeners.delete(l);
  }, prefs);
