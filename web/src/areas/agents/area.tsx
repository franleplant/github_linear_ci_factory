import { ArrowRightLeft, Bot, Flag, Hand, PenLine, Repeat, Scale, SlidersHorizontal, Workflow } from "lucide-react";
import { lazy } from "react";
import { call } from "../../api/client";
import { fromServer, t } from "../../text";
import { type Area, StatusMark, screen } from "../../ui";

export const agents: Area = {
  path: "agents",
  name: t("Agents"),
  icon: Workflow,
  key: "a",
  also: t("bots ai assistants"),
  starts: [
    { name: t("New agent"), also: t("create start add make bot"), to: "/agents/new" },
  ],
  page: screen(() => import("./Agents").then((m) => m.Agents)),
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
        const all = (await call("agents.list", {})).items;
        const words = text.toLowerCase().split(/\s+/);
        return all
          .filter((a) => words.every((w) => `${a.member.name} ${a.about}`.toLowerCase().includes(w)))
          .slice(0, 8)
          .map((a) => ({ subject: `agent:${a.member.id}`, title: a.member.name }));
      },
    },
    { kind: "flag", name: t("Odd behavior"), icon: Flag, to: (id) => `/agents/flag/${id}`, preview: lazy(() => import("./Flags").then((m) => ({ default: m.FlagInShort }))), look: async (id) => ({ title: (await call("flags.get", { flag: id })).title }) },
    {
      kind: "trouble",
      name: t("In each other's way"),
      icon: Repeat,
      to: (id) => `/agents/trouble/${id}`,
      preview: lazy(() => import("./Trouble").then((m) => ({ default: m.TroubleInShort }))),
      look: async (id) => ({ title: (await import("./Trouble")).troubleTitle(await call("trouble.get", { trouble: id })) }),
    },
    { kind: "move", name: t("Moved work"), icon: ArrowRightLeft, to: (id) => `/agents/moved/${id}`, look: async (id) => ({ title: t("Work for {name}", { name: (await call("moves.get", { move: id })).agent_name }) }) },
    { kind: "correction", name: t("Correction"), icon: PenLine, to: (id) => `/agents/correction/${id}`, look: async (id) => ({ title: (await call("corrections.get", { correction: id })).text }) },
    { kind: "approval", name: t("Approval"), icon: Hand, to: (id) => `/agents/approval/${id}`, brief: lazy(() => import("./Approvals").then((m) => ({ default: m.ApprovalInShort }))), look: async (id) => ({ title: fromServer((await call("approvals.get", { approval: id })).title) }) },
    {
      kind: "steering",
      name: t("Steered agent work"),
      icon: SlidersHorizontal,
      to: (id) => `/agents/steering/${id}`,
      look: async (id) => {
        const { kind } = (await call("fleet.steering", { steering: id })).steering;
        return { title: kind === "pause" ? t("Pause of agent work") : kind === "stop" ? t("Stop of agent work") : t("New priority for agent work") };
      },
    },
    ...(["rule", "rule_proposal"] as const).map((kind) => ({
      kind,
      name: kind === "rule" ? t("Rule") : t("Proposed rule"),
      icon: Scale,
      to: (id: string) => `/agents/rule/${encodeURIComponent(id)}`,
      look: async (id: string) => {
        const x = await call("rules.get", { rule: id });
        return { title: fromServer((x.rule?.reads ?? x.proposal?.reads)?.title ?? "") };
      },
    })),
  ],
};
