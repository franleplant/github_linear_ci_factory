import { ArrowRightLeft, Bot, Cpu, Flag, Hand, Coins, KeyRound, PenLine, Repeat, Scale, SlidersHorizontal, Unplug, Workflow } from "lucide-react";
import { lazy } from "react";
import { call } from "../../api/client";
import { fromServer, t } from "../../text";
import { type Area, StatusMark, screen } from "../../ui";

export const agents: Area = {
  path: "agents",
  name: t("Agents"),
  icon: Workflow,
  key: "a",
  also: t("bots ai assistants what the agents do"),
  starts: [
    { name: t("New agent"), also: t("create start add make bot"), to: "/agents/new" },
  ],
  pages: [
    { name: t("All agents"), also: t("list fleet what each team delivers"), to: "/agents/all" },
    { name: t("Odd behavior"), also: t("flags problems trouble wrong"), to: "/agents/flags" },
    { name: t("Between agents"), also: t("messages told each other"), to: "/agents/between" },
    { name: t("Rules"), also: t("instructions what agents must"), to: "/agents/rules" },
    { name: t("What agents do alone"), also: t("ask first approval permission publish merge new agents"), to: "/agents/alone" },
    { name: t("What agents asked for"), also: t("access missing refused permission request"), to: "/agents/asked" },
    { name: t("Your own agent"), also: t("assistant"), to: "/agents/mine" },
    { name: t("Spot checks"), also: t("sample review"), to: "/agents/checks" },
    { name: t("Ready-made agents"), also: t("templates"), to: "/agents/ready" },
    { name: t("Connections"), also: t("tools mcp servers"), to: "/agents/connections" },
    { name: t("Models"), also: t("provider key anthropic openai llm"), to: "/agents/models" },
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
      name: t("Trouble between agents"),
      icon: Repeat,
      to: (id) => `/agents/trouble/${id}`,
      preview: lazy(() => import("./Trouble").then((m) => ({ default: m.TroubleInShort }))),
      look: async (id) => ({ title: (await import("./Trouble")).troubleTitle(await call("trouble.get", { trouble: id })) }),
    },
    { kind: "move", name: t("Moved work"), icon: ArrowRightLeft, to: (id) => `/agents/moved/${id}`, look: async (id) => ({ title: t("Work for {name}", { name: (await call("moves.get", { move: id })).agent_name }) }) },
    { kind: "correction", name: t("Correction"), icon: PenLine, to: (id) => `/agents/correction/${id}`, look: async (id) => ({ title: (await call("corrections.get", { correction: id })).text }) },
    { kind: "approval", name: t("Approval"), icon: Hand, to: (id) => `/agents/approval/${id}`, brief: lazy(() => import("./Approvals").then((m) => ({ default: m.ApprovalInShort }))), look: async (id) => ({ title: fromServer((await call("approvals.get", { approval: id })).title) }) },
    {
      kind: "access_ask",
      name: t("Access for an agent"),
      icon: KeyRound,
      to: () => "/agents/asked",
      look: async (id) => {
        const x = (await call("agents.access_asked", {})).items.find((a) => a.id === id);
        return { title: x ? t("Access to {place}", { place: x.place_name }) : t("Access for an agent") };
      },
    },
    {
      kind: "circles",
      name: t("Agent that gets nowhere"),
      icon: Repeat,
      to: () => "/agents/circles",
      look: async (id) => {
        const x = (await call("agents.circling", {})).items.find((c) => c.run === id);
        return { title: x ? x.name : t("Agent that gets nowhere") };
      },
    },
    {
      kind: "task_cost",
      name: t("Task at its limit"),
      icon: Coins,
      to: () => "/agents/limits",
      look: async (id) => {
        const x = (await call("agents.at_limit", { run: id })).items[0];
        return { title: x ? x.name : t("Task at its limit") };
      },
    },
    {
      kind: "connection",
      name: t("Connected service"),
      icon: Unplug,
      to: (id) => `/agents/connections/${id}`,
      look: async (id) => ({ title: (await call("connections.get", { connection: id })).connection.name }),
    },
    {
      kind: "provider",
      name: t("Model provider"),
      icon: Cpu,
      to: () => "/agents/models",
      look: async (id) => ({ title: (await call("providers.list", {})).items.find((p) => p.id === id)?.name ?? t("Model provider") }),
    },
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
