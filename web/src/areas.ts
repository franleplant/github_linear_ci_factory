// Every area of the product. Adding one is one line here: the menu, the command menu, the keys,
// links between areas and the addresses follow. An area describes itself in its own `area.ts`.
import { activity } from "./areas/activity/area";
import { members } from "./areas/access/area";
import { outgoing } from "./areas/outgoing/area";
import { tickets } from "./areas/tickets/area";
import { organization } from "./areas/access/settings";
import type { Area } from "./ui";

export const areas: Area[] = [
  tickets, //
  members,
  activity,
  outgoing,
  organization,
];
