import { Pencil, Plus, Target } from "lucide-react";
import type { ReactNode } from "react";
import { Link, Route, Routes, useNavigate, useParams } from "react-router";
import { useRead } from "../../api/client";
import type { Ops } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { CheckField, FormButton, Loaded, Menu, Notice, ObjectPage, Page, Row, Rows, Said, SelectField, Share, StatusMark, Tabs, TextField, Timeline } from "../../ui";
import { dayName } from "../tickets/state";
import { Cycles, OneCycle, SetUpCycles } from "./Cycles";
import { OneProject } from "./Project";
import { Insights } from "./Insights";
import { ProjectFields, fieldsOf, useTeams } from "./fields";
import { Late, Standing, likely } from "./state";
import "./plans.css";

type Lane = Ops["initiatives.roadmap"]["output"][number];
type Short = Lane["projects"][number];

function Frame(p: { at: string; wide?: boolean; actions: ReactNode; children: ReactNode }) {
  return (
    <Page
      title={t("Plans")}
      wide={p.wide ?? false}
      actions={p.actions}
      tabs={
        <Tabs
          label={t("Which plans")}
          at={p.at}
          tabs={[
            { to: "/plans", name: t("Roadmap") },
            { to: "/plans/projects", name: t("Projects") },
            { to: "/plans/cycles", name: t("Cycles") },
            { to: "/plans/insights", name: t("Insights") },
          ]}
        />
      }
    >
      {p.children}
    </Page>
  );
}
function NewProject(p: { primary?: boolean }) {
  const go = useNavigate();
  return (
    <FormButton op="projects.create" primary={p.primary ?? false} icon={<Plus aria-hidden="true" />} submit={t("Create project")} input={fieldsOf} onDone={(x) => void go(`/plans/p/${x.id}`)}>
      <ProjectFields />
    </FormButton>
  );
}
function NewInitiative() {
  const teams = useTeams();
  return (
    <FormButton
      op="initiatives.create"
      icon={<Target aria-hidden="true" />}
      submit={t("Create initiative")}
      input={(form) => ({ name: String(form.get("name")), goal: String(form.get("goal") ?? ""), teams: [String(form.get("team"))], target: String(form.get("target") ?? "") || null })}
    >
      <TextField name="name" label={t("Name")} required autoFocus maxLength={200} />
      <TextField name="goal" label={t("Goal")} hint={t("What several projects together should achieve.")} rows={3} />
      <SelectField name="team" label={t("Team that leads it")} options={teams} />
      <TextField name="target" label={t("Target date")} type="date" />
    </FormButton>
  );
}

function ProjectRows(p: { label: string; projects: Short[] }) {
  return (
    <Rows label={p.label}>
      {p.projects.map((s) => (
        <Row
          key={s.project.id}
          to={`/plans/p/${s.project.id}`}
          title={s.project.name}
          meta={
            <span className="project-meta">
              <Late late={s.likely_late} />
              {s.forecast ? likely(s.forecast) : s.project.target ? t("Target {day}", { day: dayName(s.project.target) }) : t("No date")}
              <Share percent={s.percent} label={t("{n} percent of {tickets}", { n: s.percent, tickets: plural(s.tickets, { one: "1 ticket", other: "{n} tickets" }) })} />
            </span>
          }
          status={<Standing project={s.project} />}
        />
      ))}
    </Rows>
  );
}

const noProjects = (
  <Notice title={t("No projects yet")}>
    <p>{t("A project is a piece of work with a goal and an end, for one team or several. Its progress and its likely end come from its tickets.")}</p>
  </Notice>
);

function Roadmap() {
  const read = useRead("initiatives.roadmap", {});
  return (
    <Loaded read={read}>
      {(lanes) => {
        const all = lanes.flatMap((l) => l.projects);
        const name = new Map(all.map((s) => [s.project.id, s.project.name]));
        const dated = (s: Short): boolean => Boolean(s.project.start || s.project.target || s.forecast);
        const undated = all.filter((s) => !dated(s));
        if (all.length === 0 && lanes.length === 0) return noProjects;
        return (
          <>
            {all.some(dated) && (
              <Timeline
                label={t("Projects by date")}
                groups={lanes
                  .filter((l) => l.projects.some(dated))
                  .map((l) => ({
                    key: l.initiative?.id ?? "",
                    name: <LaneName lane={l} />,
                    spans: l.projects.filter(dated).map((s) => ({
                      id: s.project.id,
                      title: s.project.name,
                      to: `/plans/p/${s.project.id}`,
                      // Without a start, it began when it was written down.
                      start: s.project.start ?? new Date(s.project.created_at).toISOString().slice(0, 10),
                      end: s.project.target,
                      done: s.percent,
                      likely: s.forecast ? ([s.forecast.early, s.forecast.late] as [string, string]) : undefined,
                      late: s.likely_late,
                      note: (
                        <>
                          <Late late={s.likely_late} />
                          {s.project.after.length > 0 && <span className="muted">{t("After {projects}", { projects: s.project.after.map((a) => name.get(a) ?? a).join(", ") })}</span>}
                        </>
                      ),
                    })),
                  }))}
              />
            )}
            {all.some(dated) && <p className="muted small">{t("A solid bar is the plan, filled as far as the work can be shown to be done. A dashed box is when it is likely to be done.")}</p>}
            {undated.length > 0 && (
              <section className="grouped">
                <header>
                  <h2>{t("Without dates")}</h2>
                </header>
                <ProjectRows label={t("Projects without dates")} projects={undated} />
              </section>
            )}
            {lanes
              .filter((l) => l.initiative && l.projects.length === 0)
              .map((l) => (
                <section key={l.initiative?.id} className="grouped">
                  <header>
                    <h2>
                      <LaneName lane={l} />
                    </h2>
                  </header>
                  <p className="muted">{t("No project serves it yet. Choose it on a project's page.")}</p>
                </section>
              ))}
          </>
        );
      }}
    </Loaded>
  );
}
function LaneName(p: { lane: Lane }) {
  const x = p.lane.initiative;
  if (!x) return <>{t("For no larger goal")}</>;
  return (
    <Link to={`/plans/i/${x.id}`} dir="auto">
      {x.name}
    </Link>
  );
}

function Projects() {
  const now = useRead("projects.list", {});
  const over = useRead("projects.list", { over: true }).data?.items ?? [];
  return (
    <Loaded read={now}>
      {(r) => (
        <>
          {r.items.length ? <ProjectRows label={t("Projects")} projects={r.items} /> : noProjects}
          {over.length > 0 && (
            <section className="grouped">
              <header>
                <h2>{t("Over")}</h2>
              </header>
              <ProjectRows label={t("Projects that are over")} projects={over} />
            </section>
          )}
        </>
      )}
    </Loaded>
  );
}

function OneInitiative() {
  const { id = "" } = useParams();
  const read = useRead("initiatives.get", { initiative: id });
  return (
    <Loaded read={read}>
      {(lane) => {
        const x = lane.initiative;
        if (!x) return null;
        return (
          <ObjectPage
            subject={`initiative:${id}`}
            title={x.name}
            crumbs={[{ name: t("Plans"), to: "/plans" }]}
            status={x.over ? <StatusMark mark="done">{t("Over")}</StatusMark> : <StatusMark mark="half" tone="active">{t("Active")}</StatusMark>}
            facts={x.target ? <span>{t("Target {day}", { day: dayName(x.target) })}</span> : undefined}
            actions={
              <FormButton
                op="initiatives.edit"
                editing={{ subject: `initiative:${id}`, version: lane.version }}
                icon={<Pencil aria-hidden="true" />}
                submit={t("Save")}
                input={(form) => ({ initiative: id, name: String(form.get("name")), goal: String(form.get("goal") ?? ""), target: String(form.get("target") ?? ""), over: form.get("over") !== null })}
              >
                <TextField name="name" label={t("Name")} required autoFocus maxLength={200} defaultValue={x.name} />
                <TextField name="goal" label={t("Goal")} rows={3} defaultValue={x.goal} />
                <TextField name="target" label={t("Target date")} type="date" defaultValue={x.target ?? ""} />
                <CheckField name="over" label={t("It is reached, or given up")} defaultChecked={x.over} />
              </FormButton>
            }
          >
            {x.goal && <Said text={x.goal} />}
            {lane.projects.length > 0 ? (
              <>
                <Share percent={lane.percent} label={t("{n} percent of the work can be shown to be done", { n: lane.percent })} />
                <ProjectRows label={t("Projects")} projects={lane.projects} />
              </>
            ) : (
              <Notice title={t("No project serves it yet")}>
                <p>{t("Choose this initiative on a project's page.")}</p>
              </Notice>
            )}
          </ObjectPage>
        );
      }}
    </Loaded>
  );
}

function CyclesPage() {
  const { team = "" } = useParams();
  const go = useNavigate();
  const teams = useRead("access.teams", {});
  return (
    <Loaded read={teams}>
      {(r) => {
        const all = r.items.map((x) => ({ id: x.scope.slice("team:".length), name: x.name }));
        const here = all.find((x) => x.id === team) ?? all[0];
        return (
          <Frame
            at="/plans/cycles"
            actions={
              here && (
                <>
                  {all.length > 1 && <Menu label={t("Choose a team")} button={<bdi>{here.name}</bdi>} choices={all.map((x) => ({ name: x.name, chosen: x === here, run: () => void go(`/plans/cycles/${x.id}`) }))} />}
                  <SetUpCycles team={here.id} />
                </>
              )
            }
          >
            {here ? (
              <Cycles team={here.id} />
            ) : (
              <Notice title={t("No team yet")}>
                <p>{t("Cycles belong to a team. Create one under Tickets first.")}</p>
              </Notice>
            )}
          </Frame>
        );
      }}
    </Loaded>
  );
}

function InsightsPage() {
  const go = useNavigate();
  const { team } = useParams();
  const teams = useRead("access.teams", {});
  return (
    <Loaded read={teams}>
      {(page) => {
        const all = page.items.map((x) => ({ id: x.scope.slice("team:".length), name: x.name }));
        const here = all.find((x) => x.id === team) ?? all[0];
        return (
          <Frame
            at="/plans/insights"
            actions={here && all.length > 1 && <Menu label={t("Choose a team")} button={<bdi>{here.name}</bdi>} choices={all.map((x) => ({ name: x.name, chosen: x === here, run: () => void go(`/plans/insights/${x.id}`) }))} />}
          >
            {here ? (
              <Insights team={here.id} />
            ) : (
              <Notice title={t("No team yet")}>
                <p>{t("Insights are about a team's work. Create a team under Tickets first.")}</p>
              </Notice>
            )}
          </Frame>
        );
      }}
    </Loaded>
  );
}

export function Plans() {
  const create = (
    <>
      <NewInitiative />
      <NewProject primary />
    </>
  );
  return (
    <Routes>
      <Route path="p/:id" element={<OneProject />} />
      <Route path="i/:id" element={<OneInitiative />} />
      <Route path="c/:id" element={<OneCycle />} />
      <Route path="projects" element={<Frame at="/plans/projects" actions={create}><Projects /></Frame>} />
      <Route path="cycles/:team?" element={<CyclesPage />} />
      <Route path="insights/:team?/:of?" element={<InsightsPage />} />
      <Route path="*" element={<Frame at="/plans" wide actions={create}><Roadmap /></Frame>} />
    </Routes>
  );
}
