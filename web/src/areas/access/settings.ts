import { ClipboardCheck, Settings, User, Users } from "lucide-react";
import { call } from "../../api/client";
import { t } from "../../text";
import { type Area, EVERYONE, screen } from "../../ui";

export const organization: Area = {
  path: "organization",
  name: t("Organization"),
  icon: Settings,
  key: "o",
  page: screen(() => import("./Organization").then((m) => m.Organization)),
  pages: [
    { name: t("Audit log"), also: t("history who did what security"), to: "/organization/audit" },
    { name: t("Access reviews"), also: t("who can do what permissions check"), to: "/organization/reviews" },
  ],
  kinds: [
    { kind: "access_review", name: t("Access review"), icon: ClipboardCheck, to: (id) => `/organization/reviews/${id}`, look: async () => ({ title: t("Access review") }) },
    {
      kind: "member",
      name: t("Member"),
      icon: User,
      to: (id) => `/members/m/${id}`,
      look: async (id) => ({ title: (await call("access.who", { member: id })).name }),
      find: async (text) => {
        const { items } = await call("access.members", EVERYONE);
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
