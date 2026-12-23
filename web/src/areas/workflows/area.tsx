import { Eye, Play, Rocket, SquareTerminal, Workflow } from "lucide-react";
import { lazy } from "react";
import { call } from "../../api/client";
import { t } from "../../text";
import type { Area } from "../../ui";
import { DeploymentMark, DoorMark, RunMark, WorkflowMark, percentOut } from "./marks";

const fits = (text: string, ...parts: string[]): boolean =>
  text
    .toLowerCase()
    .split(/\s+/)
    .every((w) => parts.join(" ").toLowerCase().includes(w));

/** Previews and terminals are one thing to the server, and share a page. */
const door = async (id: string) => {
  const d = await call("previews.get", { preview: id });
  return { title: d.name, status: <DoorMark door={d} /> };
};

export const workflows: Area = {
  path: "workflows",
  name: t("Workflows"),
  icon: Workflow,
  key: "w",
  page: lazy(() => import("./Workflows").then((m) => ({ default: m.Workflows }))),
  kinds: [
    {
      kind: "workflow",
      name: t("Workflow"),
      icon: Workflow,
      to: (id) => `/workflows/w/${id}`,
      look: async (id) => {
        const { workflow } = await call("workflows.get", { workflow: id });
        return { title: workflow.name, status: <WorkflowMark status={workflow.status} /> };
      },
      find: async (text) =>
        (await call("workflows.list", {})).items
          .filter((w) => fits(text, w.name, w.about))
          .slice(0, 5)
          .map((w) => ({ subject: `workflow:${w.id}`, title: w.name, status: <WorkflowMark status={w.status} /> })),
    },
    {
      kind: "run",
      name: t("Run"),
      icon: Play,
      to: (id) => `/workflows/run/${id}`,
      look: async (id) => {
        const { run } = await call("runs.get", { run: id });
        return { title: run.name, status: <RunMark run={run} /> };
      },
      find: async (text) =>
        (await call("runs.list", {})).items
          .filter((r) => fits(text, r.name, r.id, r.contents?.commit ?? ""))
          .slice(0, 5)
          .map((r) => ({ subject: `run:${r.id}`, title: r.name, status: <RunMark run={r} /> })),
    },
    {
      kind: "deployment",
      name: t("Deployment"),
      icon: Rocket,
      to: (id) => `/workflows/deployment/${id}`,
      look: async (id) => {
        const { deployment: d } = await call("deployments.get", { deployment: id });
        return { title: t("{name} to {target}", { name: d.name, target: d.target }), status: <DeploymentMark state={d.state} percent={percentOut(d)} /> };
      },
    },
    { kind: "preview", name: t("Preview"), icon: Eye, to: (id) => `/workflows/preview/${id}`, look: door },
    { kind: "terminal", name: t("Terminal"), icon: SquareTerminal, to: (id) => `/workflows/preview/${id}`, look: door },
  ],
  connected: async (subject) => {
    if (!subject.startsWith("run:")) return [];
    const { run, led_to } = await call("runs.get", { run: subject.slice("run:".length) });
    return [
      ...(run.cause.run ? [{ how: t("Started by"), subject: `run:${run.cause.run}` }] : []),
      ...(run.cause.repeats ? [{ how: t("Repeats"), subject: `run:${run.cause.repeats}` }] : []),
      ...(run.deploys ? [{ how: t("Part of"), subject: `deployment:${run.deploys.deployment}` }] : []),
      ...(run.behind ? [{ how: t("Keeps open"), subject: `${run.behind.kind}:${run.behind.door}` }] : []),
      ...led_to.map((r) => ({ how: t("Led to"), subject: `run:${r.id}` })),
    ];
  },
};
