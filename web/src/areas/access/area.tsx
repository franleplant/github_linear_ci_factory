import { UserRound, Users } from "lucide-react";
import { lazy } from "react";
import { call, callAll } from "../../api/client";
import { t } from "../../text";
import type { Area } from "../../ui";

export const members: Area = {
  path: "members",
  name: t("Members"),
  icon: Users,
  key: "m",
  page: lazy(() => import("./Members").then((m) => ({ default: m.Members }))),
  kinds: [
    // An agent has a page of its own, with all it does. This is its place among the members. People
    // are found by the search of everything.
    { kind: "member", name: t("Member"), icon: UserRound, to: (id) => `/members/m/${id}`, look: async (id) => ({ title: (await call("access.member", { member: id })).member.name }) },
    {
      kind: "team",
      name: t("Team"),
      icon: Users,
      to: (id) => `/members/t/${id}`,
      look: async (id) => ({ title: (await call("access.team", { team: id })).place.name }),
      find: async (text) => {
        const words = text.toLowerCase().split(/\s+/);
        return (await callAll("access.teams", {}))
          .map((x) => ({ subject: x.scope, title: x.name }))
          .filter((x) => words.every((w) => `${x.subject} ${x.title}`.toLowerCase().includes(w)))
          .slice(0, 5);
      },
    },
  ],
};
