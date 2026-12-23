import { CircleDot } from "lucide-react";
import { lazy } from "react";
import { call } from "../../api/client";
import { t } from "../../text";
import type { Area } from "../../ui";
import { State } from "./state";

export const tickets: Area = {
  path: "tickets",
  name: t("Tickets"),
  icon: CircleDot,
  key: "t",
  page: lazy(() => import("./Tickets").then((m) => ({ default: m.Tickets }))),
  kinds: [
    {
      kind: "ticket",
      name: t("Ticket"),
      icon: CircleDot,
      to: (id) => `/tickets/t/${id}`,
      written: /(?<![\w&/#])#([0-9a-z]{5,12})\b/,
      look: async (id) => {
        const { ticket } = await call("tickets.get", { ticket: id });
        return { title: ticket.title, status: <State ticket={ticket} /> };
      },
      find: async (text) => {
        const teams = await call("access.teams", {});
        const pages = await Promise.all(teams.items.slice(0, 5).map((x) => call("tickets.list", { team: x.scope.slice("team:".length), limit: 500 })));
        const words = text.toLowerCase().split(/\s+/);
        return pages
          .flatMap((p) => p.items)
          .filter((x) => words.every((w) => `${x.id} ${x.title}`.toLowerCase().includes(w)))
          .slice(0, 8)
          .map((x) => ({ subject: `ticket:${x.id}`, title: x.title, status: <State ticket={x} /> }));
      },
    },
  ],
};
