// Every area of the product. Adding one is one line here: the menu, the command menu, the keys,
// links between areas and the addresses follow. An area describes itself in its own `area.ts`.
import { inbox } from "./areas/inbox/area";
import { members } from "./areas/access/area";
import { queue } from "./areas/queue/area";
import { code } from "./areas/code/area";
import { plans } from "./areas/plans/area";
import { search } from "./areas/search/area";
import { tickets } from "./areas/tickets/area";
import { organization } from "./areas/access/settings";
import type { Area } from "./ui";

export const areas: Area[] = [
  inbox, //
  tickets,
  code,
  plans,
  queue,
  search,
  members,
  organization,
];
