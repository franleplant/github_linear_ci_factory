import { ChevronDown } from "lucide-react";
import { type CSSProperties, type KeyboardEvent, type ReactNode, useEffect, useId, useRef, useState } from "react";
import { Link, useNavigate } from "react-router";
import { t } from "../text";
import { isFree } from "./arrival";
import { Repeated, useCommand } from "./commands";
import { prefs, usePrefs } from "./prefs";
import { NamesLead } from "./who";

const target = (li: Element): HTMLElement | null => li.querySelector<HTMLElement>("a.row-main, button.row-main");

/** Rows that J and K, or the arrow keys, move through. Enter opens one. */
export function Rows(p: { label: string; className?: string; /** How many `cells` its rows have. */ cells?: number; children: ReactNode }) {
  const ref = useRef<HTMLUListElement>(null);
  const move = (by: number): boolean => {
    // Several lists on one page are one way down.
    const lists = [...(ref.current?.closest("dialog, main")?.querySelectorAll("ul.rows") ?? [])];
    const rows = lists.flatMap((l) => [...l.children].map(target)).filter((r) => r !== null);
    const at = rows.findIndex((r) => r.closest("li")?.contains(document.activeElement));
    // Where one of them is open beside the list, the way goes on from there.
    const open = rows.findIndex((r) => r.matches("[aria-current]"));
    const from = at < 0 ? open : at;
    const next = rows[from < 0 ? (by > 0 ? 0 : rows.length - 1) : from + by];
    next?.focus();
    return next !== undefined;
  };
  useEffect(() => {
    const down = (e: globalThis.KeyboardEvent) => {
      const at = document.activeElement;
      // Whoever just came to the page, by the menu or a tab, means the list.
      const free = isFree(at) || ref.current?.contains(at) || at?.closest(".side nav, .tabs, .bulk");
      // One of them answers: the one someone is in, or else the first.
      const mine = document.activeElement?.closest("ul.rows") ?? document.querySelector("main ul.rows");
      // The list before this one may have just moved here because of the same key.
      if (e.defaultPrevented || !free || mine !== ref.current || !prefs().letterKeys || e.metaKey || e.ctrlKey || e.altKey || (e.key !== "j" && e.key !== "k")) return;
      if (move(e.key === "j" ? 1 : -1)) e.preventDefault();
    };
    addEventListener("keydown", down);
    return () => removeEventListener("keydown", down);
  }, []);
  const arrows = (e: KeyboardEvent) => {
    if (!(e.target instanceof HTMLElement && e.target.matches(".row-main"))) return;
    if ((e.key === "ArrowDown" || e.key === "ArrowUp") && move(e.key === "ArrowDown" ? 1 : -1)) e.preventDefault();
  };
  return (
    <Repeated value={true}>
      <ul className={p.className ? `rows ${p.className}` : "rows"} {...(p.cells ? { style: { "--cells": p.cells } as CSSProperties } : {})} aria-label={p.label} ref={ref} onKeyDown={arrows}>
        <NamesLead value={false}>{p.children}</NamesLead>
      </ul>
    </Repeated>
  );
}

/**
 * One line of a list. The whole of it opens `to`. Actions at its end work by themselves. What is said
 * beside the name goes in `cells`, as many in each row of a list, so that each is in a column of its own.
 */
export function Row(p: { to?: string; id?: string; title: string; lead?: ReactNode; status?: ReactNode; meta?: ReactNode; cells?: ReactNode[]; actions?: ReactNode }) {
  const title = (
    <span className="name" dir="auto">
      {p.title}
    </span>
  );
  if (p.cells)
    return (
      <li className="row celled">
        {p.lead && <span className="row-lead">{p.lead}</span>}
        {p.to ? (
          <Link className="row-main" to={p.to}>
            {title}
          </Link>
        ) : (
          <span className="row-main">{title}</span>
        )}
        <span className="row-end">
          {p.cells.map((c, i) => (
            <span key={i} className="meta row-cell">
              {c}
            </span>
          ))}
          <span className="row-actions">{p.actions}</span>
        </span>
      </li>
    );
  return (
    <li className="row">
      {p.lead ?? (p.id && <span className="mono muted">{p.id}</span>)}
      {p.to ? (
        <Link className="row-main" to={p.to}>
          {title}
        </Link>
      ) : (
        <span className="row-main">{title}</span>
      )}
      {(p.meta || p.status || p.actions) && (
        <span className="row-end">
          {p.meta && <span className="meta">{p.meta}</span>}
          {p.status}
          {p.actions && <span className="row-actions">{p.actions}</span>}
        </span>
      )}
    </li>
  );
}

type TabShown = { to: string; name: string; count?: number | undefined; /** Opened now and then. It waits behind "More", unless it is the one that is open. */ rare?: boolean };
/** Views of the same thing. Each has its own address. */
export function Tabs(p: { label: string; at: string; tabs: TabShown[] }) {
  const { full } = usePrefs();
  const rare = full ? [] : p.tabs.filter((x) => x.rare && x.to !== p.at);
  return (
    <nav className="tabs" aria-label={p.label}>
      {p.tabs
        .filter((x) => !rare.includes(x))
        .map((x) => (
          <Tab key={x.to} {...x} here={x.to === p.at} />
        ))}
      {rare.length > 0 && <Rare tabs={rare} />}
    </nav>
  );
}
/** On a phone they follow the others, because that bar scrolls anyway. */
function Rare(p: { tabs: TabShown[] }) {
  const [open, setOpen] = useState(false);
  const id = useId();
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const away = (e: PointerEvent) => !box.current?.contains(e.target as Node) && setOpen(false);
    document.addEventListener("pointerdown", away);
    return () => document.removeEventListener("pointerdown", away);
  }, [open]);
  return (
    <div
      ref={box}
      className="tabs-rare"
      data-open={open}
      onBlur={(e) => e.relatedTarget && !box.current?.contains(e.relatedTarget) && setOpen(false)}
      onKeyDown={(e) => {
        if (e.key !== "Escape" || !open) return;
        e.stopPropagation();
        setOpen(false);
        box.current?.querySelector("button")?.focus();
      }}
    >
      <button type="button" aria-expanded={open} aria-controls={id} onClick={() => setOpen(!open)}>
        {t("More")} <ChevronDown aria-hidden="true" />
      </button>
      {/* A tab that was chosen leaves this list, and the list closes with the focus. */}
      <div id={id} onClick={() => setOpen(false)}>
        {p.tabs.map((x) => (
          <Tab key={x.to} {...x} here={false} />
        ))}
      </div>
    </div>
  );
}
/** Also in the command menu, unless it is the one being shown. */
function Tab(p: { to: string; name: string; count?: number | undefined; here: boolean }) {
  const go = useNavigate();
  useCommand(p.here ? null : { id: `go:tab:${p.to}`, name: p.name, run: () => void go(p.to) });
  // A phone does not show all of many tabs, so the one that is open comes into view.
  const ref = useRef<HTMLAnchorElement>(null);
  useEffect(() => {
    const bar = ref.current?.parentElement;
    if (!p.here || !ref.current || !bar) return;
    const tab = ref.current.getBoundingClientRect();
    const seen = bar.getBoundingClientRect();
    if (tab.left < seen.left || tab.right > seen.right) bar.scrollLeft += tab.left + tab.width / 2 - seen.left - seen.width / 2;
  }, [p.here]);
  return (
    <Link ref={ref} to={p.to} aria-current={p.here ? "page" : undefined}>
      {p.name} {p.count !== undefined && <span className="count">{p.count}</span>}
    </Link>
  );
}

/** Gets the next page when it comes into view, or when pressed. */
export function More(p: { next: string | null | undefined; busy?: boolean; onMore: () => void }) {
  const ref = useRef<HTMLButtonElement>(null);
  const latest = useRef(p.onMore);
  latest.current = p.onMore;
  useEffect(() => {
    if (!ref.current || !p.next || p.busy) return;
    // Several can come at once when the page was busy, the newest last.
    const watch = new IntersectionObserver((seen) => seen.at(-1)?.isIntersecting && latest.current(), { rootMargin: "400px" });
    watch.observe(ref.current);
    return () => watch.disconnect();
  }, [p.next, p.busy]);
  return p.next ? (
    <button type="button" className="button quiet" ref={ref} aria-busy={p.busy} onClick={p.onMore}>
      {t("Show more")}
    </button>
  ) : null;
}
