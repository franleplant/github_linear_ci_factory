import { lazy } from "react";
import { CalendarRange, LayoutDashboard, MessageSquareQuote, Rocket, Signpost, Target } from "lucide-react";
import { call } from "../../api/client";
import { t } from "../../text";
import { type Area, screen } from "../../ui";
import { cycleName } from "../tickets/state";
import { Standing, isOver } from "./state";

export const plans: Area = {
  path: "plans",
  name: t("Plans"),
  icon: Rocket,
  key: "l",
  also: t("goals projects roadmap epics milestones"),
  starts: [
    { name: t("New project"), also: t("create add goal plan epic"), to: "/plans", command: "form:projects.create", needs: "write" },
  ],
  pages: [
    { name: t("Goals"), also: t("change direction stop steer objectives"), to: "/plans" },
    { name: t("Projects"), to: "/plans/projects" },
    { name: t("Cycles"), also: t("sprints iterations"), to: "/plans/cycles" },
    { name: t("Roadmap"), also: t("timeline dates calendar gantt"), to: "/plans/dates" },
    { name: t("Insights"), also: t("reports statistics charts velocity burndown"), to: "/plans/insights" },
    { name: t("Customers"), also: t("feedback requests clients accounts who asked support"), to: "/plans/customers" },
    { name: t("Dashboards"), also: t("charts numbers metrics"), to: "/plans/dashboards" },
  ],
  page: screen(() => import("./Plans").then((m) => m.Plans)),
  kinds: [
    {
      kind: "project",
      name: t("Project"),
      icon: Rocket,
      to: (id) => `/plans/p/${id}`,
      brief: lazy(() => import("./InShort").then((m) => ({ default: m.ProjectInShort }))),
      look: async (id) => {
        const { project, now } = await call("projects.get", { project: id });
        return { title: project.name, status: <Standing now={now} over={isOver(project)} /> };
      },
      find: async (text) => {
        const all = await call("projects.list", {});
        return all.items
          .filter((s) => s.project.name.toLowerCase().includes(text.toLowerCase()))
          .slice(0, 5)
          .map((s) => ({ subject: `project:${s.project.id}`, title: s.project.name, status: <Standing now={s.now} over={isOver(s.project)} /> }));
      },
    },
    {
      kind: "initiative",
      name: t("Initiative"),
      icon: Target,
      to: (id) => `/plans/i/${id}`,
      look: async (id) => {
        const { initiative } = await call("initiatives.get", { initiative: id });
        return { title: initiative?.name ?? id };
      },
    },
    {
      kind: "direction",
      name: t("Change of direction"),
      icon: Signpost,
      to: (id) => `/plans/d/${id}`,
      look: async (id) => ({ title: t("Change of direction: {project}", { project: (await call("directions.get", { direction: id })).project }) }),
    },
    { kind: "dashboard", name: t("Dashboard"), icon: LayoutDashboard, to: (id) => `/plans/dashboards/${id}`, look: async (id) => ({ title: (await call("dashboards.get", { dashboard: id })).name }) },
    { kind: "customer", name: t("Customer"), icon: MessageSquareQuote, to: (id) => `/plans/customers/${id}`, look: async (id) => ({ title: (await call("customers.get", { customer: id })).customer.name }) },
    { kind: "cycle", name: t("Cycle"), icon: CalendarRange, to: (id) => `/plans/c/${id}`, look: async (id) => ({ title: cycleName((await call("cycles.get", { cycle: id })).id) }) },
  ],
};
