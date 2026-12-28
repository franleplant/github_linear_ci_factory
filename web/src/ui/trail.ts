// The way someone came. Every page that is opened from another one stands after it, and the ones
// before it stay on screen, whichever area they are of: the first one in the menu, the others as edges
// beside the page. So there is one way to move around for everything: open a thing to go in, press
// what is to its left to be back where you were.
import { useEffect, useMemo, useSyncExternalStore } from "react";
import { type Location, useLocation, useNavigationType } from "react-router";
import type { Area } from "./things";

/** Something in the list that this was opened from. */
export type Beside = { to: string; name: string };
export type Stop = {
  /** What page it is, whichever of its tabs shows: `/pulls/12`. */
  page: string;
  /** Where it was left: `/pulls/12/code#line`. */
  to: string;
  /** Whose it is, which gives its color and its icon. */
  area: string;
  /** Where it is in the history of the browser, if it was on screen. */
  at?: number;
  /** The list that it was opened from, for going on to the next one. */
  list?: Beside[];
};

/** What a page of each kind of object is called in an address. Two addresses that fit are the same page. */
export type Shapes = RegExp[];
const literal = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
export function shapesOf(areas: Area[]): Shapes {
  const shapes = areas
    .flatMap((a) => a.kinds ?? [])
    .flatMap((k) => {
      // The identifier is what changes with it. Most are words, some only numbers.
      const [word, count] = [k.to("zz9"), k.to("7")];
      if (!count.split("/").includes("7") || count.includes("?")) return [];
      const id = word.split("/").includes("zz9") ? "[^/?#]+" : "\\d+";
      return [`^${count.split("/").map((s) => (s === "7" ? id : literal(s))).join("/")}(?=[/?#]|$)`];
    });
  // The longest first: a commit of a repository before the repository.
  return [...new Set(shapes)].sort((a, b) => b.split("/").length - a.split("/").length).map((s) => new RegExp(s));
}

/** The page that an address is on: that of one object, the one thing open in a list, or else the area. */
export function pageOf(to: string, shapes: Shapes): string {
  const need = /^\/home\/?\?(?:.*&)?(need=[^&#]+)/.exec(to);
  if (need) return `/home?${need[1]}`;
  if (/^\/chat(?=[/?#]|$)/.test(to)) return "/chat";
  for (const s of shapes) {
    const found = s.exec(to);
    if (found) return found[0];
  }
  const [area = "", ...rest] = to.split(/[?#]/)[0]?.split("/").slice(1) ?? [];
  // A conversation is beside the list of them, like a repository is beside its files, so that is one page.
  return area === "code" && rest[0] ? `/code/${rest[0]}` : `/${area}`;
}
/** A form for something new. Once that is made, nobody wants to be back at the form. */
export const isForm = (to: string): boolean => /\/new(-template)?\/?(?=[?#]|$)/.test(to);
const areaOf = (page: string): string => page.split(/[/?]/)[1] ?? "";

/**
 * The way after going to `to`. The first page of an area begins a new one. Going to a page that is on
 * the way already is going back to it. What was made with a form stands after the page that the form was on.
 */
export function gone(way: Stop[], to: string, how: "PUSH" | "REPLACE" | "POP", at: number | undefined, shapes: Shapes, list?: Beside[]): Stop[] {
  const page = pageOf(to, shapes);
  const area = areaOf(page);
  const last = way.at(-1);
  const left = last && last.page !== page && isForm(last.to) ? [...way.slice(0, -1), ...(isForm(last.page) ? [] : [{ page: last.page, to: last.page, area: last.area }])] : way;
  const base = how === "REPLACE" ? way.slice(0, -1) : left;
  const before = base.findIndex((s) => s.page === page);
  const kept = before >= 0 ? base[before] : how === "REPLACE" ? way.at(-1) : undefined;
  const stop: Stop = { page, to, area, ...(at === undefined ? {} : { at }), ...(list ? { list } : kept?.list && (kept.page === page || how === "REPLACE") ? { list: kept.list } : {}) };
  if (to.replace(/\/$/, "") === `/${area}` && before < 0) return [stop];
  if (before >= 0) return [...base.slice(0, before), stop];
  if (base.length > 0) return [...base, stop];
  if (page === `/${area}`) return [stop];
  // Someone came by a link. The way back is then the list that it is in.
  return [{ page: `/${area}`, to: `/${area}`, area }, stop];
}

/**
 * Each page of the way is said once. The menu says where it began, and the edges are what was opened
 * since. So the first page of a place is only in the menu, and pressing it there is going back to it.
 */
export function parted(way: Stop[], first: string | undefined): { began: Stop | undefined; edges: Stop[] } {
  const before = way.slice(0, -1);
  const began = before[0] && before[0].page === first ? before[0] : undefined;
  return { began, edges: began ? before.slice(1) : before };
}

const KEPT = "ways";
const ways = new Map<string, Stop[]>();
try {
  for (const [k, w] of JSON.parse(sessionStorage.getItem(KEPT) ?? "[]") as [string, Stop[]][]) ways.set(k, w);
} catch {
  // What is kept there is only for comfort.
}
function keep(key: string, way: Stop[]): void {
  ways.delete(key);
  ways.set(key, way);
  while (ways.size > 60) ways.delete(ways.keys().next().value as string);
  try {
    sessionStorage.setItem(KEPT, JSON.stringify([...ways].slice(-20)));
  } catch {
    // It is full, or not allowed.
  }
}

/** The names of pages, from the page itself, or from the link that leads to it until that is there. */
type Name = { name: string; /** Whose color it has, if that is not where it is. */ area?: string | undefined };
const names = new Map<string, Name>();
const listeners = new Set<() => void>();
let version = 0;
export function called(page: string, name: string, area?: string): void {
  const known = names.get(page);
  if (!name || (known?.name === name && known.area === (area ?? known.area))) return;
  names.set(page, { name, area: area ?? known?.area });
  version++;
  for (const l of listeners) l();
}
const subscribe = (l: () => void) => {
  listeners.add(l);
  return () => listeners.delete(l);
};
export function useNamed(): (page: string) => Name | undefined {
  useSyncExternalStore(subscribe, () => version);
  return (page) => names.get(page);
}
export const isNamed = (page: string): boolean => names.has(page);

/** What was in the list when something in it was opened. */
let from: Beside[] | undefined;
export function leaving(list: Beside[] | undefined): void {
  from = list;
}

let current: { mark: string; way: Stop[] } = { mark: "", way: [] };
const addressOf = (l: Location) => l.pathname + l.search + l.hash;
/** The page on screen, for what names itself. */
export const here = (): Stop | undefined => current.way.at(-1);

/** Whether the way already says this page, so that the page need not. */
export const onTheWay = (to: string, shapes: Shapes): boolean => current.way.slice(0, -1).some((s) => s.page === pageOf(to, shapes));

/** The way to the page on screen, which comes last. Called once, by the shell. */
export function useWay(areas: Area[]): { way: Stop[]; back: boolean } {
  const location = useLocation();
  const how = useNavigationType();
  const shapes = useMemo(() => shapesOf(areas), [areas]);
  const to = addressOf(location);
  const mark = `${location.key} ${to}`;
  const was = useMemo(() => ({ way: [] as Stop[], back: false }), []);
  if (current.mark !== mark) {
    const at = (history.state as { idx?: number } | null)?.idx;
    const known = how === "POP" ? ways.get(mark) : undefined;
    const list = from?.some((x) => x.to === to) ? from : undefined;
    from = undefined;
    const way = known ?? gone(how === "POP" ? [] : current.way, to, how, at, shapes, list);
    was.back = way.length < current.way.length;
    current = { mark, way };
  }
  const { way } = current;
  useEffect(() => keep(mark, way), [mark, way]);
  return { way, back: was.back };
}
