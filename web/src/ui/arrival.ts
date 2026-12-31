// Where the focus goes when someone opens another page. A page that changes without being loaded
// again says nothing to a screen reader, so its title gets the focus, and is read.
import { type RefObject, useEffect, useLayoutEffect, useRef } from "react";

let arriving = false;
/** Nobody is at anything on this page yet. */
export const isFree = (at = document.activeElement): boolean => at === document.body || at?.id === "main" || /^H[1-3]$/.test(at?.tagName ?? "");

/** The address changed. The title may not be there yet: many pages are fetched first. */
export function arrive(main: HTMLElement | null): void {
  arriving = true;
  scrollTo(0, 0);
  // Moving between tabs keeps the focus on the tab.
  if (main?.contains(document.activeElement)) return;
  main?.focus({ preventScroll: true });
  main?.querySelector<HTMLElement>("h1")?.focus({ preventScroll: true });
}

/** Where someone was on each page they left: how far down, and at which link. */
const places = new Map<string, { top: number; link: string | undefined }>();
/** Remembers it for as long as this page is shown. */
export function useMyPlace(key: string): void {
  useLayoutEffect(() => {
    const place = { top: 0, link: undefined as string | undefined };
    const scrolled = () => (place.top = scrollY);
    const at = (e: Event) => {
      const link = e.target instanceof Element && e.target.closest<HTMLElement>("main a[href]");
      if (link) place.link = link.getAttribute("href") ?? undefined;
      places.set(key, place);
    };
    addEventListener("scroll", scrolled, { passive: true });
    addEventListener("focusin", at);
    addEventListener("click", at, true);
    return () => {
      removeEventListener("scroll", scrolled);
      removeEventListener("focusin", at);
      removeEventListener("click", at, true);
    };
  }, [key]);
}
/**
 * Someone went back. They go on where they were, once that is there again: what is on the page may be
 * fetched first. Whoever does something meanwhile is left alone. Says whether there is a place to go back to.
 */
export function comeBack(main: HTMLElement | null, key: string): boolean {
  const place = places.get(key);
  if (!main || !place?.link) return false;
  const { top, link } = place;
  const until = Date.now() + 3000;
  let theirs = false;
  const acts = () => (theirs = true);
  const kinds = ["wheel", "keydown", "pointerdown", "touchstart"] as const;
  for (const k of kinds) addEventListener(k, acts, { once: true, passive: true });
  const look = () => {
    const it = theirs ? undefined : [...main.querySelectorAll<HTMLElement>("a[href]")].find((a) => a.getAttribute("href") === link);
    if (!it && !theirs && Date.now() < until) return void setTimeout(look, 30);
    for (const k of kinds) removeEventListener(k, acts);
    if (theirs) return;
    if (!it) return arrive(main);
    scrollTo(0, top);
    it.focus({ preventScroll: true });
  };
  look();
  return true;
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
