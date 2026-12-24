// The operations an agent can be given, by area, in the words the rest of the product uses.
import { titleOf } from "../../api/client";
import { type OpName, ops } from "../../api/ops.gen";
import { fromServer, inOrder, t } from "../../text";

const areaNames: Record<string, string> = {
  access: t("Members, teams and access"),
  agents: t("Agents"),
  agent_programs: t("Agent programs"),
  budgets: t("Budgets"),
  chat: t("Chat"),
  checks: t("Checks"),
  code: t("Code"),
  connections: t("Connections"),
  evidence: t("Evidence"),
  cycles: t("Cycles"),
  emergency: t("Emergency stop"),
  files: t("Files"),
  initiatives: t("Initiatives"),
  memory: t("Team memory"),
  providers: t("Models"),
  projects: t("Projects"),
  proposals: t("Proposals"),
  pulls: t("Pull requests"),
  runs: t("Runs"),
  secrets: t("Secrets"),
  templates: t("Templates"),
  teams: t("Teams"),
  tests: t("Tests"),
  tickets: t("Tickets"),
  assistant: t("Your own agent"),
  freedom: t("What agents may do alone"),
  moves: t("Moving work"),
  spotchecks: t("Spot checks"),
  corrections: t("Corrections of agents"),
  trouble: t("Agents in each other's way"),
  views: t("Views"),
  workflows: t("Workflows"),
};
export const areaName = (area: string): string => areaNames[area] ?? fromServer(area.charAt(0).toUpperCase() + area.slice(1).replaceAll("_", " "));

/** Every area with its operations. Those of the runner program are for machines only. */
export const areas: { area: string; all: OpName[] }[] = (() => {
  const by = new Map<string, OpName[]>();
  for (const op of Object.keys(ops).sort() as OpName[]) {
    const area = op.split(".")[0] ?? "";
    if (area !== "machines") by.set(area, [...(by.get(area) ?? []), op]);
  }
  return [...by].map(([area, all]) => ({ area, all })).sort((a, b) => inOrder(areaName(a.area), areaName(b.area)));
})();

/** `tickets.*` or `tickets.create`, in words. */
export function toolName(tool: string): string {
  const area = tool.split(".")[0] ?? "";
  if (tool.startsWith("@")) return tool.endsWith(".*") ? t("{area}: everything", { area }) : `${area}: ${tool.slice(area.length + 1)}`;
  if (tool.endsWith(".*")) return t("{area}: everything", { area: areaName(area) });
  return tool in ops ? `${areaName(area)}: ${titleOf(tool as OpName)}` : tool;
}
