// The few places that are always one step away. Everything else is one step deeper: from the
// object it belongs to, from the place that holds it, or from the page More.
//
// A new area needs no line here. It is then listed under "Set up once", which is right for
// settings. An area that people come back to every day belongs to one of the places.
import { Bot, House, type LucideIcon, MessagesSquare, Rocket } from "lucide-react";
import { areas } from "./areas";
import { t } from "./text";
import type { Area } from "./ui";

export type Place = {
  id: string;
  name: string;
  icon: LucideIcon;
  /** What it opens on. */
  leads: Area;
  /** What it holds besides, one step deeper. */
  holds: Area[];
  /** Those of them that people go to every day. The menu shows them while someone is there, and the rest are on More. */
  daily: Area[];
};

/** The first of `paths` that exists leads, so that a place moves to the better page the day it lands. */
function place(id: string, name: string, icon: LucideIcon, leads: string[], daily: string[], rarely: string[] = []): Place[] {
  const known = [...new Set([...leads, ...daily, ...rarely])].flatMap((path) => areas.filter((a) => a.path === path));
  const [first, ...rest] = known;
  return first && leads.includes(first.path) ? [{ id, name, icon, leads: first, holds: rest, daily: rest.filter((a) => daily.includes(a.path)) }] : [];
}

/** In the order of the menu. */
export const places: Place[] = [
  ...place("now", t("Now"), House, ["home"], [], ["inbox", "search"]),
  ...place("work", t("Work"), Rocket, ["plans"], ["tickets", "pulls", "code"], ["queue", "evidence", "docs"]),
  ...place("agents", t("Agents"), Bot, ["agents", "activity"], ["workflows", "activity"]),
  ...place("talk", t("Talk"), MessagesSquare, ["chat"], []),
];

/** What no place holds, which is what is set up once. */
export const others: Area[] = areas.filter((a) => !places.some((p) => p.leads === a || p.holds.includes(a)));

const first = (path: string): string => path.split("/")[1] ?? "";

/** The place that a page belongs to, given the address of the page. */
export function placeOf(path: string): Place | undefined {
  return places.find((p) => [p.leads, ...p.holds].some((a) => a.path === first(path)));
}
