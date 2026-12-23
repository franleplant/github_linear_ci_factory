import "./access.css";
import { Settings, User, Users } from "lucide-react";
import { call } from "../../api/client";
import { t } from "../../text";
import type { Area } from "../../ui";
import { Members } from "./Members";
import { Organization } from "./Organization";

export const members: Area = {
  path: "members",
  name: t("Members"),
  icon: Users,
  key: "m",
  page: Members,
  kinds: [
    {
      kind: "member",
      name: t("Member"),
      icon: User,
      to: (id) => `/members/m/${id}`,
      look: async (id) => ({ title: (await call("access.who", { member: id })).name }),
      find: async (text) => {
        const { items } = await call("access.members", {});
        const wanted = text.toLowerCase();
        return items
          .filter((m) => m.name.toLowerCase().includes(wanted))
          .slice(0, 8)
          .map((m) => ({ subject: `member:${m.id}`, title: m.name }));
      },
    },
    {
      kind: "team",
      name: t("Team"),
      icon: Users,
      to: (id) => `/members/t/${id}`,
      look: async (id) => ({ title: (await call("access.team", { team: id })).place.name }),
      find: async (text) => {
        const { items } = await call("access.teams", {});
        const wanted = text.toLowerCase();
        return items
          .filter((x) => `${x.name} ${x.scope}`.toLowerCase().includes(wanted))
          .slice(0, 5)
          .map((x) => ({ subject: x.scope, title: x.name }));
      },
    },
  ],
};

export const organization: Area = { path: "organization", name: t("Organization"), icon: Settings, key: "o", page: Organization };
