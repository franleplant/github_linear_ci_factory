// Whether someone had a thing on screen to its end, for pages where several are settled at once.
import { type RefObject, useEffect, useRef, useState } from "react";

/** How long its last line has to be in view, in milliseconds. Whoever only scrolls past has not seen it. */
const LOOK = 600;

/** How much of the page the bar at its end can cover, and on a phone the menu below that. */
const covered = () => (matchMedia("(max-width: 720px)").matches ? 130 : 70);
/** Whether it is in view, or `margin` pixels away from it. */
export function useInView(of: RefObject<HTMLElement | null>, margin: number): boolean {
  const [inside, setInside] = useState(false);
  useEffect(() => {
    if (!of.current) return;
    const watch = new IntersectionObserver((all) => setInside(all.at(-1)?.isIntersecting ?? false), { rootMargin: `${margin > 0 ? margin : 0}px 0px ${margin}px` });
    watch.observe(of.current);
    return () => watch.disconnect();
  }, [of, margin]);
  return inside;
}

/** Its last line. Tells once it was in view for a moment. */
export function SeenEnd(p: { onSeen: () => void }) {
  const line = useRef<HTMLSpanElement>(null);
  const inside = useInView(line, -covered());
  const seen = useRef(p.onSeen);
  seen.current = p.onSeen;
  useEffect(() => {
    if (!inside) return;
    const timer = setTimeout(() => document.visibilityState === "visible" && seen.current(), LOOK);
    return () => clearTimeout(timer);
  }, [inside]);
  return <span ref={line} className="seen-end" />;
}
