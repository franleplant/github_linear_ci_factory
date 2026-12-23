// Every area of the product. Adding one is one line here: the menu, the command menu, the keys,
// links between areas and the addresses follow. An area describes itself in its own `area.ts`.
import { outgoing } from "./areas/outgoing/area";
import { activity } from "./areas/activity/area";
import { members } from "./areas/access/area";
import { agents } from "./areas/agents/area";
import { evidence } from "./areas/evidence/area";
import { documents } from "./areas/documents/area";
import { queue } from "./areas/queue/area";
import { code } from "./areas/code/area";
import { plans } from "./areas/plans/area";
import { organization } from "./areas/access/settings";
import { tickets } from "./areas/tickets/area";
import { workflows } from "./areas/workflows/area";
import { chat } from "./areas/chat/area";
import type { Area } from "./ui";

export const areas: Area[] = [
  tickets, //
  code,
  plans,
  workflows,
  agents,
  evidence,
  documents,
  queue,
  members,
  activity,
  outgoing,
  organization,
  chat,
];
