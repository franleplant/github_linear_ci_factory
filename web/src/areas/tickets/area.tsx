import { Brain, CalendarClock, CircleDot, CopyPlus, Eye, Split } from "lucide-react";
import { lazy } from "react";
import { call } from "../../api/client";
import { t } from "../../text";
import { type Area, screen } from "../../ui";
import { sentence } from "./history";
import { ProposalMark, State, titleOfGoal } from "./state";

export const tickets: Area = {
  path: "tickets",
  name: t("Tickets"),
  icon: CircleDot,
  key: "t",
  also: t("issues tasks bugs work backlog"),
  starts: [
    { name: t("New ticket"), also: t("write create add open issue task bug report"), to: "/tickets", command: "form:tickets.create", keys: "c", named: (text) => t("New ticket “{text}”", { text }), here: lazy(() => import("./NewTicket").then((m) => ({ default: m.NewTicketHere }))) },
    { name: t("Your tickets"), also: t("my mine assigned issues tasks work"), to: "/tickets/yours" },
  ],
  outside: { path: "send", page: lazy(() => import("./Outside").then((m) => ({ default: m.FromOutside }))) },
  page: screen(() => import("./Tickets").then((m) => m.Tickets)),
  kinds: [
    {
      kind: "ticket",
      name: t("Ticket"),
      icon: CircleDot,
      to: (id) => `/tickets/t/${id}`,
      happened: (what) => sentence(what, what.event.subject.slice("ticket:".length)),
      written: /(?<![\w&/#])#((?=\d*[a-z])[0-9a-z]{5,12})\b/,
      look: async (id) => {
        const { ticket } = await call("tickets.get", { ticket: id });
        return { title: ticket.title, status: <State ticket={ticket} /> };
      },
      brief: lazy(() => import("./Ticket").then((m) => ({ default: m.TicketInShort }))),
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
    {
      kind: "proposal",
      name: t("Proposal"),
      icon: Split,
      to: (id) => `/tickets/proposal/${id}`,
      look: async (id) => {
        const p = await call("proposals.get", { proposal: id });
        return { title: titleOfGoal(p.goal), status: <ProposalMark state={p.state} /> };
      },
    },
    {
      kind: "view",
      name: t("View"),
      icon: Eye,
      to: (id) => `/tickets/view/${id}`,
      look: async (id) => ({ title: (await call("views.get", { view: id })).name }),
    },
    {
      kind: "schedule",
      name: t("Repeating ticket"),
      icon: CalendarClock,
      to: (id) => `/tickets/repeating/${id}`,
      look: async (id) => ({ title: (await call("recurring.get", { schedule: id })).title }),
    },
    {
      kind: "memory",
      name: t("Saved fact"),
      icon: Brain,
      to: (id) => `/tickets/fact/${id}`,
      look: async (id) => {
        const f = await call("memory.get", { fact: id });
        return { title: f.word ?? f.text };
      },
    },
    {
      kind: "template",
      name: t("Template"),
      icon: CopyPlus,
      to: (id) => `/tickets/template/${id}`,
      look: async (id) => ({ title: (await call("templates.get", { template: id })).name }),
    },
  ],
};
