// Which one of a list is open beside it. The address says so, by a name in its query.
import { useSyncExternalStore } from "react";
import { useHref, useLocation, useNavigate, useSearchParams } from "react-router";

const listeners = new Set<() => void>();
const subscribe = (l: () => void) => {
  listeners.add(l);
  return () => listeners.delete(l);
};

/** Opens another one of the list. */
export function useOpenBeside(name: string): (value: string) => void {
  const go = useNavigate();
  return (value) => {
    void go(`?${name}=${encodeURIComponent(value)}`, { replace: true });
    for (const l of listeners) l();
  };
}

/**
 * The one that the address asks for. A page usually follows its address when it finds the time. Whoever
 * goes on to the next one and at once presses the letter that answers means that one, and not the one
 * before, so here a change by `useOpenBeside` is there before the next key.
 */
export function useBeside(name: string): string | null {
  const [query] = useSearchParams();
  const here = useHref(useLocation().pathname);
  // On the way to another page the address is already that page's.
  const ahead = useSyncExternalStore(subscribe, () => (location.pathname === here ? location.search : undefined));
  return (ahead === undefined ? query : new URLSearchParams(ahead)).get(name);
}
