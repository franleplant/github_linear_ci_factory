// Every area of the product. Adding one is one line here: the menu, the command menu, the keys,
// links between areas and the addresses follow. An area describes itself in its own `area.ts`.
import { members } from "./areas/access/area";
import { plans } from "./areas/plans/area";
import { organization } from "./areas/access/settings";
import { tickets } from "./areas/tickets/area";
import { workflows } from "./areas/workflows/area";
import type { Area } from "./ui";

export const areas: Area[] = [
  tickets, //
  plans,
  workflows,
  members,
  organization,
];
