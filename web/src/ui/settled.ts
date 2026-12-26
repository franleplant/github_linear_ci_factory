import { useQueryClient } from "@tanstack/react-query";
import { type RefObject, useEffect, useLayoutEffect, useRef } from "react";
import { useLocation } from "react-router";

/** Whoever waits longer than this sees what is there, and lines where the rest will be. */
const LONGEST = 400;

/**
 * The parts of a page are read apart from each other, and one that comes late would push down what is
 * under it, just as someone presses it. So what a page is about shows once its first answers are there,
 * or after four tenths of a second. Its title and tabs show at once, and so does a page whose answers are known.
 */
export function useSettled(page: RefObject<HTMLElement | null>): void {
  const client = useQueryClient();
  const { pathname } = useLocation();
  const first = useRef(true);
  const loads = () => page.current?.querySelector('[data-state="loading"]') != null;
  useLayoutEffect(() => {
    const el = page.current;
    // Another address on the same page can be a dialog over it, which is no reason to hide the page.
    const news = first.current ? client.getQueryCache().getAll().some((q) => q.state.status === "pending") : false;
    first.current = false;
    if (!el || !(news || loads())) return;
    el.dataset.settling = "true";
    return () => void delete el.dataset.settling;
  }, [pathname]);
  // By now all that is on the page has begun to ask.
  useEffect(() => {
    const el = page.current;
    if (!el?.dataset.settling) return;
    const until = performance.now() + LONGEST;
    let quiet = 0;
    let frame = 0;
    const look = () => {
      // What came may show something that asks again, so it has to be quiet twice.
      quiet = loads() || client.isFetching({ predicate: (q) => q.state.status === "pending" && q.isActive() }) > 0 ? 0 : quiet + 1;
      if (quiet > 1 || performance.now() > until) delete el.dataset.settling;
      else frame = requestAnimationFrame(look);
    };
    look();
    return () => cancelAnimationFrame(frame);
  }, [pathname]);
}
