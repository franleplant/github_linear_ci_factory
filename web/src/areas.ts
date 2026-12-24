// Every area of the product. Adding one is one line here: the menu, the command menu, the keys,
// links between areas and the addresses follow. An area describes itself in its own `area.ts`.
import { home } from "./areas/home/area";
import { inbox } from "./areas/inbox/area";
import { outgoing } from "./areas/outgoing/area";
import { activity } from "./areas/activity/area";
import { moderation } from "./areas/moderation/area";
import { holds } from "./areas/holds/area";
import { status } from "./areas/status/area";
import { firstSteps } from "./areas/start/area";
import { exports } from "./areas/exports/area";
import { settings } from "./areas/settings/area";
import { imports } from "./areas/imports/area";
import { members } from "./areas/access/area";
import { programs } from "./areas/programs/area";
import { agents } from "./areas/agents/area";
import { evidence } from "./areas/evidence/area";
import { documents } from "./areas/documents/area";
import { queue } from "./areas/queue/area";
import { code } from "./areas/code/area";
import { pulls } from "./areas/pulls/area";
import { plans } from "./areas/plans/area";
import { search } from "./areas/search/area";
import { organization } from "./areas/access/settings";
import { tickets } from "./areas/tickets/area";
import { workflows } from "./areas/workflows/area";
import { chat } from "./areas/chat/area";
import type { Area } from "./ui";

/** Where someone arrives who names no page. */
export const start = home;

export const areas: Area[] = [
  home, //
  inbox,
  tickets,
  pulls,
  code,
  plans,
  workflows,
  agents,
  evidence,
  documents,
  queue,
  search,
  members,
  activity,
  programs,
  outgoing,
  settings,
  firstSteps,
  exports,
  moderation,
  holds,
  status,
  imports,
  organization,
  chat,
];
