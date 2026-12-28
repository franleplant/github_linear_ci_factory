// What few need to know, one gesture away: under the pointer, at the keyboard, or under a finger.
import { Info } from "lucide-react";
import { type ReactNode, type RefObject, useCallback, useEffect, useId, useRef, useState } from "react";
import { t } from "../text";

const GAP = 6;
const EDGE = 8;
/** Below what it is about, or above where there is no room, and never off the screen. */
function place(box: HTMLElement, by: Element, end: boolean): void {
  const at = by.getBoundingClientRect();
  const { width, height } = box.getBoundingClientRect();
  const rtl = getComputedStyle(by).direction === "rtl";
  const x = end !== rtl ? at.right - width : at.left;
  const below = at.bottom + GAP;
  box.style.left = `${Math.max(EDGE, Math.min(x, innerWidth - width - EDGE))}px`;
  box.style.top = `${below + height > innerHeight - EDGE && at.top > height + GAP ? at.top - height - GAP : below}px`;
}

/** Shows `box` beside `by`, above everything else, until it is closed, Escape is pressed or the page moves. */
function useShown(box: RefObject<HTMLElement | null>, by: () => Element | null | undefined, open: boolean, close: () => void, end = false): void {
  useEffect(() => {
    const from = by();
    if (!open || !box.current || !from) return;
    box.current.showPopover();
    place(box.current, from, end);
    // What is behind it, such as a dialog, stays open.
    const key = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.stopPropagation();
      e.preventDefault();
      close();
    };
    const away = (e: Event) => !(e.target instanceof Node && (from.contains(e.target) || box.current?.contains(e.target))) && close();
    addEventListener("keydown", key, true);
    addEventListener("pointerdown", away, true);
    addEventListener("scroll", away, { capture: true, passive: true });
    return () => {
      removeEventListener("keydown", key, true);
      removeEventListener("pointerdown", away, true);
      removeEventListener("scroll", away, { capture: true });
      box.current?.hidePopover();
    };
  }, [open]);
}

/**
 * A small mark that tells more about what is beside it. It opens under the pointer, with the keyboard,
 * and by a tap. It is for what explains. What stops, warns, or cannot be taken back is written on the page.
 */
export function Tip(p: { id?: string; children: ReactNode }) {
  const own = useId();
  const id = p.id ?? own;
  const button = useRef<HTMLButtonElement>(null);
  const box = useRef<HTMLSpanElement>(null);
  const [open, setOpen] = useState(false);
  // It was pressed, so it stays when the pointer leaves.
  const [kept, setKept] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const close = useCallback(() => {
    clearTimeout(timer.current);
    setOpen(false);
    setKept(false);
  }, []);
  useEffect(() => () => clearTimeout(timer.current), []);
  useShown(box, () => button.current, open, close);
  const enter = (e: { pointerType: string }) => {
    if (e.pointerType !== "mouse") return;
    clearTimeout(timer.current);
    timer.current = setTimeout(() => setOpen(true), 120);
  };
  const leave = (e: { pointerType: string }) => {
    if (e.pointerType !== "mouse" || kept) return;
    // Long enough to move onto it.
    clearTimeout(timer.current);
    timer.current = setTimeout(close, 160);
  };
  return (
    <span className="tip" onPointerEnter={enter} onPointerLeave={leave}>
      <button
        ref={button}
        type="button"
        className="tip-mark"
        // The name of a field stays that of the field alone, and what this says is heard with it.
        aria-label={t("What this means")}
        aria-expanded={open}
        aria-describedby={id}
        onClick={(e) => {
          e.preventDefault();
          clearTimeout(timer.current);
          if (open && kept) return close();
          setOpen(true);
          setKept(true);
        }}
        onBlur={close}
      >
        <Info aria-hidden="true" />
      </button>
      <span ref={box} id={id} role="tooltip" popover="manual" className="tip-box">
        {p.children}
      </span>
    </span>
  );
}

/**
 * More about a row, for whoever stays on it with the pointer or the keyboard. With a finger the row opens
 * instead, so it holds only what is on that page too.
 */
export function Peek(p: { children: ReactNode }) {
  const at = useRef<HTMLSpanElement>(null);
  const box = useRef<HTMLSpanElement>(null);
  const [open, setOpen] = useState(false);
  const close = useCallback(() => setOpen(false), []);
  useShown(box, () => at.current?.closest("li"), open, close, true);
  useEffect(() => {
    const row = at.current?.closest("li");
    if (!row) return;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const later = () => {
      clearTimeout(timer);
      timer = setTimeout(() => setOpen(true), 450);
    };
    const enter = (e: PointerEvent) => e.pointerType === "mouse" && later();
    const focus = (e: FocusEvent) => e.target instanceof Element && e.target.matches(".row-main:focus-visible") && later();
    const leave = () => {
      clearTimeout(timer);
      setOpen(false);
    };
    row.addEventListener("pointerenter", enter);
    row.addEventListener("pointerleave", leave);
    row.addEventListener("focusin", focus);
    row.addEventListener("focusout", leave);
    return () => {
      clearTimeout(timer);
      row.removeEventListener("pointerenter", enter);
      row.removeEventListener("pointerleave", leave);
      row.removeEventListener("focusin", focus);
      row.removeEventListener("focusout", leave);
    };
  }, []);
  return (
    <span ref={at} className="peek">
      {/* The page of the row says all of it, so nobody has to hear it at each row. */}
      <span ref={box} popover="manual" aria-hidden="true" className="tip-box peek-box">
        {open && p.children}
      </span>
    </span>
  );
}
