// The few places that are always one step away. Everything else is one step deeper: from the
// object it belongs to, from the place that holds it, or from the page More.
//
// A new area needs no line here. It is then listed under "Set up once", which is right for
// settings. An area that people come back to every day belongs to one of the places.
import { Bot, CircleDot, Code, GitPullRequest, Inbox, type LucideIcon, MessagesSquare, Target, Workflow } from "lucide-react";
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
  /** One of the few that a phone has in its bar. */
  phone: boolean;
};

function place(id: string, name: string, icon: LucideIcon, leads: string, holds: string[] = [], phone = false): Place[] {
  const first = areas.find((a) => a.path === leads);
  return first ? [{ id, name, icon, leads: first, holds: areas.filter((a) => holds.includes(a.path)), phone }] : [];
}

/** In the order of the menu, in the words that people know from other tools. */
export const places: Place[] = [
  ...place("inbox", t("Inbox"), Inbox, "home", ["inbox", "search"], true),
  ...place("tickets", t("Tickets"), CircleDot, "tickets", [], true),
  ...place("pulls", t("Pull requests"), GitPullRequest, "pulls", ["queue", "evidence"], true),
  ...place("agents", t("Agents"), Bot, "agents", ["activity"], true),
  ...place("chat", t("Chat"), MessagesSquare, "chat", ["docs"], true),
  ...place("goals", t("Goals"), Target, "plans"),
  ...place("code", t("Code"), Code, "code"),
  ...place("workflows", t("Workflows"), Workflow, "workflows"),
];

/** What no place holds, which is what is set up once. */
export const others: Area[] = areas.filter((a) => !places.some((p) => p.leads === a || p.holds.includes(a)));

const first = (path: string): string => path.split("/")[1] ?? "";

/** The place that a page belongs to, given the address of the page. */
export function placeOf(path: string): Place | undefined {
  return places.find((p) => [p.leads, ...p.holds].some((a) => a.path === first(path)));
}
