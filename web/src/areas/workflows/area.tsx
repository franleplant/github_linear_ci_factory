import { Blocks, Eye, Laptop, ListChecks, Play, Rocket, SquareTerminal, Wallet, Workflow } from "lucide-react";
import { call } from "../../api/client";
import { t } from "../../text";
import { type Area, RunMark, screen } from "../../ui";
import { CheckMark, DeploymentMark, DoorMark, WorkflowMark, percentOut } from "./marks";

const fits = (text: string, ...parts: string[]): boolean =>
  text
    .toLowerCase()
    .split(/\s+/)
    .every((w) => parts.join(" ").toLowerCase().includes(w));

/** Previews, terminals and workbenches are one thing to the server. */
const door = async (id: string) => {
  const d = await call("previews.get", { preview: id });
  return { title: d.name, status: <DoorMark door={d} /> };
};

export const workflows: Area = {
  path: "workflows",
  name: t("Workflows"),
  icon: Workflow,
  key: "w",
  also: t("ci builds pipelines jobs checks tests failed runs"),
  starts: [
    {
      name: t("New workflow"),
      also: t("automate automation rule trigger schedule when every"),
      to: "/workflows/new",
      command: "form:workflows.save",
      needs: "write",
      // "When a ticket gets the label bug, …" is no ticket.
      named: (text) => (t("when whenever every each if once after").split(" ").includes(text.toLowerCase().split(/[\s,]+/)[0] ?? "") ? t("New workflow “{text}”", { text }) : undefined),
    },
  ],
  pages: [
    { name: t("Deployments"), also: t("releases environments targets ship"), to: "/workflows/targets" },
    { name: t("Previews"), also: t("try environments"), to: "/workflows/previews" },
    { name: t("Workbenches"), also: t("terminals"), to: "/workflows/workbenches" },
    { name: t("Unreliable tests"), also: t("flaky"), to: "/workflows/tests" },
    { name: t("Machines"), also: t("runners"), to: "/workflows/machines" },
    { name: t("Secrets"), also: t("variables passwords keys"), to: "/workflows/secrets" },
    { name: t("Budgets"), also: t("cost limit set spending agents"), to: "/workflows/budgets" },
    { name: t("Usage"), also: t("cost minutes spending what agents cost money bill"), to: "/workflows/usage" },
  ],
  page: screen(() => import("./Workflows").then((m) => m.Workflows)),
  kinds: [
    { kind: "budget", name: t("Budget"), icon: Wallet, to: () => "/workflows/budgets", look: async () => ({ title: t("Budget") }) },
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
    {
      // Everything that checked one version: `checks:REPOSITORY/COMMIT`.
      kind: "checks",
      name: t("Checks"),
      icon: ListChecks,
      to: (id) => `/workflows/checks/${id}`,
      look: async (id) => {
        const [repo = "", commit = ""] = id.split("/");
        const { checks } = await call("checks.list", { repo, commit });
        const worst = (["failed", "running", "passed"] as const).find((s) => checks.some((c) => c.state === s));
        return { title: t("Checks on {commit}", { commit: commit.slice(0, 8) }), status: <CheckMark state={worst ?? "none"} /> };
      },
    },
    {
      // By its name if it is built in, and by its workflow otherwise.
      kind: "component",
      name: t("Component"),
      icon: Blocks,
      to: (id) => `/workflows/component/${id}`,
      look: async (id) => ({ title: (await call("components.get", { component: id })).component.name }),
      find: async (text) =>
        (await call("components.list", { search: text })).items.slice(0, 5).map((c) => ({ subject: `component:${c.id}`, title: c.name })),
    },
    { kind: "preview", name: t("Preview"), icon: Eye, to: (id) => `/workflows/preview/${id}`, look: door },
    { kind: "terminal", name: t("Terminal"), icon: SquareTerminal, to: (id) => `/workflows/preview/${id}`, look: door },
    { kind: "workbench", name: t("Workbench"), icon: Laptop, to: (id) => `/workflows/workbench/${id}`, look: door },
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
