// Where the focus goes when someone opens another page. A page that changes without being loaded
// again says nothing to a screen reader, so its title gets the focus, and is read.
import { type RefObject, useEffect, useLayoutEffect, useRef } from "react";

let arriving = false;
/** Nobody is at anything on this page yet. */
export const isFree = (at = document.activeElement): boolean => at === document.body || at?.id === "main" || at?.tagName === "H1";

/** The address changed. The title may not be there yet: many pages are fetched first. */
export function arrive(main: HTMLElement | null): void {
  arriving = true;
  scrollTo(0, 0);
  // Moving between tabs keeps the focus on the tab.
  if (main?.contains(document.activeElement)) return;
  main?.focus({ preventScroll: true });
  main?.querySelector<HTMLElement>("h1")?.focus({ preventScroll: true });
}

/** For the title of a page. It takes the focus if someone just came here and has not gone on to anything else. */
export function useHeading(title: string): RefObject<HTMLHeadingElement | null> {
  const heading = useRef<HTMLHeadingElement>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: one page can become another in place.
  useEffect(() => {
    if (arriving && isFree()) heading.current?.focus({ preventScroll: true });
    arriving = false;
  }, [title]);
  return heading;
}

/**
 * For something that goes away once it was pressed. Whoever pressed it with the keyboard goes on at
 * the heading of the part it was in, and not at the top of the page.
 */
export function useStay(): RefObject<HTMLSpanElement | null> {
  const box = useRef<HTMLSpanElement>(null);
  useLayoutEffect(() => {
    const it = box.current;
    return () => {
      if (!it?.contains(document.activeElement)) return;
      const parts: HTMLElement[] = [];
      for (let at = it.parentElement; at && at.id !== "main"; at = at.parentElement) if (at.matches("section, article, .page")) parts.push(at);
      setTimeout(() => {
        const heading = parts.find((p) => p.isConnected)?.querySelector<HTMLElement>("h1, h2, h3");
        if (!heading || !isFree()) return;
        heading.tabIndex = -1;
        heading.focus({ preventScroll: true });
      });
    };
  }, []);
  return box;
}
