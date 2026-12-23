import { Bot, Flag, Workflow } from "lucide-react";
import { lazy } from "react";
import { call } from "../../api/client";
import { t } from "../../text";
import { type Area, StatusMark } from "../../ui";
import { flagNames } from "./tools";

export const agents: Area = {
  path: "agents",
  name: t("Agents"),
  icon: Workflow,
  key: "a",
  page: lazy(() => import("./Agents").then((m) => ({ default: m.Agents }))),
  kinds: [
    {
      kind: "agent",
      name: t("Agent"),
      icon: Bot,
      to: (id) => `/agents/a/${id}`,
      look: async (id) => {
        const a = await call("agents.get", { agent: id });
        return { title: a.member.name, ...(a.paused ? { status: <StatusMark mark="paused" tone="wait">{t("Paused")}</StatusMark> } : {}) };
      },
      find: async (text) => {
        const all = await call("agents.list", {});
        const words = text.toLowerCase().split(/\s+/);
        return all.items
          .filter((a) => words.every((w) => `${a.member.name} ${a.about}`.toLowerCase().includes(w)))
          .slice(0, 8)
          .map((a) => ({ subject: `agent:${a.member.id}`, title: a.member.name }));
      },
    },
    { kind: "flag", name: t("Odd behavior"), icon: Flag, to: (id) => `/agents/flag/${id}`, look: async (id) => ({ title: flagNames[(await call("flags.get", { flag: id })).kind] }) },
  ],
};
