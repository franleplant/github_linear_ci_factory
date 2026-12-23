// Every area of the product. Adding one is one line here: the menu, the command menu and the
// addresses follow.
import type { ComponentType } from "react";
import { Members } from "./areas/access/Members";
import { Tickets } from "./areas/tickets/Tickets";

export type Area = { path: string; name: string; page: ComponentType };
export const areas: Area[] = [
  { path: "tickets", name: "Tickets", page: Tickets },
  { path: "members", name: "Members", page: Members },
];
