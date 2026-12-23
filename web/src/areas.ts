// Every area of the product. Adding one is one line here: the menu, the command menu, the keys,
// links between areas and the addresses follow. An area describes itself in its own `area.ts`.
import { members } from "./areas/access/area";
import { plans } from "./areas/plans/area";
import { tickets } from "./areas/tickets/area";
import { organization } from "./areas/access/settings";
import { chat } from "./areas/chat/area";
import type { Area } from "./ui";

export const areas: Area[] = [
  tickets, //
  plans,
  members,
  organization,
  chat,
];
