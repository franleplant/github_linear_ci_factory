import { Pencil, Plus, Target } from "lucide-react";
import type { ReactNode } from "react";
import { Link, Route, Routes, useNavigate, useParams } from "react-router";
import { useAll, useRead } from "../../api/client";
import type { Movement, Ops } from "../../api/ops.gen";
import { dayAt, plural, rich, t } from "../../text";
import { By, CheckField, FormButton, Loaded, Menu, Notice, ObjectPage, Page, Rows, Said, Section, SelectField, Share, Tag, SteerButton, Steered, Tabs, TextField, Timeline, Who, prefs, usePrefs, yoursFirst } from "../../ui";
import { dayName, daysName } from "../tickets/state";
import { Customers, NewCustomer, OneCustomer } from "./Customers";
import { Cycles, OneCycle, SetUpCycles } from "./Cycles";
import { Dashboards, NewDashboard, OneDashboard, Wall } from "./Dashboards";
import { OneDirection } from "./Direction";
import { LeaveOut } from "./LeaveOut";
import { OneProject } from "./Project";
import { Moved, Reason } from "./Slip";
import { Insights } from "./Insights";
import { ProjectFields, fieldsOf, useTeams } from "./fields";
import { Doubted, HowItStands, Late, Standing, isOver, likely, waitsItsTurn } from "./state";
import "./plans.css";

type Lane = Ops["initiatives.roadmap"]["output"][number];
type Short = Lane["projects"][number];

function Frame(p: { at: string; wide?: boolean; actions: ReactNode; more?: ReactNode; children: ReactNode }) {
  return (
    <Page
      title={t("Goals")}
      wide={p.wide ?? false}
      actions={p.actions}
      more={p.more}
      tabs={
        <Tabs
          label={t("Which plans")}
          at={p.at}
          tabs={[
            { to: "/plans", name: t("Goals") },
            { to: "/plans/projects", name: t("Projects") },
            { to: "/plans/cycles", name: t("Cycles"), rare: true },
            { to: "/plans/dates", name: t("Roadmap"), rare: true },
            { to: "/plans/insights", name: t("Insights"), rare: true },
            { to: "/plans/customers", name: t("Customers"), rare: true },
            { to: "/plans/dashboards", name: t("Dashboards"), rare: true },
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
  if (useTeams().length === 0) return null;
  return (
    <FormButton op="projects.create" primary={p.primary ?? false} icon={<Plus aria-hidden="true" />} submit={t("Create project")} input={fieldsOf} onDone={(x) => void go(`/plans/p/${x.id}`)}>
      <ProjectFields />
    </FormButton>
  );
}
function NewInitiative() {
  const teams = useTeams();
  if (teams.length === 0) return null;
  return (
    <FormButton
      op="initiatives.create"
      icon={<Target aria-hidden="true" />}
      submit={t("Create goal")}
      input={(form) => ({ name: String(form.get("name")), goal: String(form.get("goal") ?? ""), teams: [String(form.get("team"))], target: String(form.get("target") ?? "") || null })}
    >
      <TextField name="name" label={t("Name")} required autoFocus maxLength={200} />
      <TextField name="goal" label={t("Goal")} hint={t("What several projects together should achieve.")} rows={3} />
      <SelectField name="team" label={t("Team that leads it")} options={teams} />
      <TextField name="target" label={t("Target date")} type="date" />
    </FormButton>
  );
}

/** Whoever can go on with it. */
const atWork = (now: Movement) => now.workers.filter((w) => !(now.held_up ?? []).includes(w));
/** The first of them, and how many more. */
function Workers(p: { now: Movement }) {
  const [first = "", ...more] = atWork(p.now);
  return (
    <>
      <Who id={first} />
      {more.length > 0 && <span>{t("and {n} more", { n: more.length })}</span>}
    </>
  );
}

/** What someone put first leads. What stands still is why someone looks, so it comes next. Otherwise their order stays. */
const need = (s: Short): number => (s.first ? -1 : isOver(s.project) || waitsItsTurn(s.now) ? 3 : s.now.stand === "finished" ? 4 : s.now.stand === "stuck" ? 0 : s.now.stand === "waits_for_person" ? 1 : 2);
const byNeed = (all: Short[]): Short[] => [...all].sort((a, b) => need(a) - need(b));

function ProjectRows(p: { label: string; projects: Short[] }) {
  const { full } = usePrefs();
  return (
    <Rows label={p.label} className={full ? "project-rows" : "project-rows few"}>
      {(full ? p.projects : byNeed(p.projects)).map((s) => (
        <li key={s.project.id} className="row">
          <span className="project-title">
            <Link className="row-main" to={`/plans/p/${s.project.id}`}>
              <span className="name" dir="auto">
                {s.project.name}
              </span>
            </Link>
            {s.first && <Tag>{t("Goes first")}</Tag>}
            <Doubted now={s.now} />
            <Late late={s.slip?.late} />
            <Reason now={s.now} slip={s.slip} />
            {full && (s.project.wanted ?? 0) > 0 && <span className="meta">{plural(s.project.wanted ?? 0, { one: "1 customer wants it", other: "{n} customers want it" })}</span>}
          </span>
          <Standing now={s.now} over={isOver(s.project)} />
          {full && <span className="meta project-workers">{atWork(s.now).length > 0 && <Workers now={s.now} />}</span>}
          <Share percent={s.percent} label={s.tickets === 0 ? t("No tickets") : full ? t("{n}% done", { n: s.percent }) : t("{n}%", { n: s.percent })} />
          {!full && <span className="meta project-soon">{s.forecast && s.now.stand !== "finished" && !isOver(s.project) && t("Likely {day}", { day: daysName(s.forecast.early, s.forecast.late) })}</span>}
          {full && <span className="meta project-date">{s.forecast ? likely(s.forecast) : s.project.target ? t("Target {day}", { day: dayName(s.project.target) }) : t("No date")}</span>}
        </li>
      ))}
    </Rows>
  );
}

const noProjects = (
  <Notice title={t("No projects yet")}>
    <p>{t("A project is a piece of work with a goal and an end, for one team or several. Its progress and its likely end come from its tickets.")}</p>
  </Notice>
);

/** The goals, each with the projects that serve it. How they lie in time is one click further. */
function Roadmap(p: { dates?: boolean }) {
  const read = useRead("initiatives.roadmap", {});
  const { full } = usePrefs();
  const onDates = full || Boolean(p.dates);
  return (
    <Loaded read={read}>
      {(lanes) => {
        const all = lanes.flatMap((l) => l.projects);
        const name = new Map(all.map((s) => [s.project.id, s.project.name]));
        const dated = (s: Short): boolean => onDates && Boolean(s.project.start || s.project.target || s.forecast);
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
                      start: s.project.start ?? dayAt(s.project.created_at),
                      end: s.project.target,
                      done: s.percent,
                      likely: s.forecast ? ([s.forecast.early, s.forecast.late] as [string, string]) : undefined,
                      late: s.likely_late,
                      note: (
                        <>
                          {s.first && <Tag>{t("Goes first")}</Tag>}
                          <Standing now={s.now} />
                          <Doubted now={s.now} />
                          <Late late={s.slip?.late} />
                          <Reason now={s.now} slip={s.slip} />
                          {s.project.after.length > 0 && (s.now.after ?? []).length === 0 && <span className="muted">{t("After {projects}", { projects: s.project.after.map((a) => name.get(a) ?? a).join(", ") })}</span>}
                        </>
                      ),
                    })),
                  }))}
              />
            )}
            {all.some(dated) && <p className="muted small">{t("A solid bar is the plan, filled as far as the work is done. A dashed box is when it is likely to be done.")}</p>}
            {lanes
              .filter((l) => !l.projects.every(dated))
              .map((l) => (
                <section key={l.initiative?.id ?? ""} className="grouped">
                  <header>
                    <h2>{l.initiative || !onDates ? <LaneName lane={l} /> : t("Without dates")}</h2>
                  </header>
                  <ProjectRows label={onDates ? t("Projects without dates") : t("Projects")} projects={l.projects.filter((s) => !dated(s))} />
                </section>
              ))}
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
    <span className="project-meta">
      <Link to={`/plans/i/${x.id}`} dir="auto">
        {x.name}
      </Link>
      <Standing now={p.lane.now} over={x.over} />
      <Doubted now={p.lane.now} />
      <Late late={p.lane.late} />
    </span>
  );
}

function Projects() {
  const now = useAll("projects.list", {});
  const over = useAll("projects.list", { over: true }).data?.items ?? [];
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
            crumbs={[{ name: t("Goals"), to: "/plans" }]}
            status={<Standing now={lane.now} over={x.over} />}
            facts={
              x.target ? (
                <>
                  <span>{t("Target {day}", { day: dayName(x.target) })}</span>
                  <Late late={lane.late} />
                </>
              ) : undefined
            }
            more={
              <>
                <SteerButton of={`initiative:${id}`} />
                <FormButton
                  op="initiatives.edit"
                  editing={`initiative:${id}`}
                  icon={<Pencil aria-hidden="true" />}
                  submit={t("Save")}
                  input={(form) => ({ initiative: id, name: String(form.get("name")), goal: String(form.get("goal") ?? ""), target: String(form.get("target") ?? ""), over: form.get("over") !== null })}
                >
                  <TextField name="name" label={t("Name")} required autoFocus maxLength={200} defaultValue={x.name} />
                  <TextField name="goal" label={t("Goal")} rows={3} defaultValue={x.goal} />
                  <TextField name="target" label={t("Target date")} type="date" defaultValue={x.target ?? ""} />
                  <CheckField name="over" label={t("It is reached, or given up")} defaultChecked={x.over} />
                </FormButton>
              </>
            }
          >
            <Steered of={`initiative:${id}`} />
            {x.goal && <Said text={x.goal} />}
            {x.over_by && <p className="ticket-meta muted">{rich("{who} marked it as over", { who: <By key="who" of={x.over_by} /> })}</p>}
            {(lane.moved ?? []).length > 0 && <Moved moved={lane.moved ?? []} />}
            {lane.projects.length > 0 && (
              <Section title={t("Where it stands")}>
                <HowItStands now={lane.now} over={x.over} />
              </Section>
            )}
            {lane.projects.length > 0 ? (
              <>
                <Share percent={lane.percent} label={t("{n} percent of the work is done", { n: lane.percent })} />
                <ProjectRows label={t("Projects")} projects={lane.projects} />
              </>
            ) : (
              <Notice title={t("No project serves it yet")}>
                <p>{t("Choose it as the goal on a project's page.")}</p>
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
  const teams = useAll("access.teams", {});
  return (
    <Loaded read={teams}>
      {(r) => {
        const all = yoursFirst(r.items).map((x) => ({ id: x.scope.slice("team:".length), name: x.name }));
        const here = all.find((x) => x.id === (team || prefs().team)) ?? all[0];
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
  const teams = useAll("access.teams", {});
  return (
    <Loaded read={teams}>
      {(page) => {
        const all = yoursFirst(page.items).map((x) => ({ id: x.scope.slice("team:".length), name: x.name }));
        const here = all.find((x) => x.id === (team || prefs().team)) ?? all[0];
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
  return (
    <Routes>
      <Route path="p/:id" element={<OneProject />} />
      <Route path="p/:id/less" element={<LeaveOut />} />
      <Route path="d/:id" element={<OneDirection />} />
      <Route path="i/:id" element={<OneInitiative />} />
      <Route path="c/:id" element={<OneCycle />} />
      <Route path="projects" element={<Frame at="/plans/projects" actions={<NewProject primary />} more={<NewInitiative />}><Projects /></Frame>} />
      <Route path="cycles/:team?" element={<CyclesPage />} />
      <Route path="dashboards" element={<Frame at="/plans/dashboards" actions={<NewDashboard />}><Dashboards /></Frame>} />
      <Route path="dashboards/:id" element={<OneDashboard />} />
      <Route path="dashboards/:id/wall" element={<Wall />} />
      <Route path="customers" element={<Frame at="/plans/customers" actions={<NewCustomer />}><Customers /></Frame>} />
      <Route path="customers/:id" element={<OneCustomer />} />
      <Route path="insights/:team?/:of?" element={<InsightsPage />} />
      <Route path="dates" element={<Frame at="/plans/dates" wide actions={<NewProject primary />} more={<NewInitiative />}><Roadmap dates /></Frame>} />
      <Route path="*" element={<Frame at="/plans" wide actions={<NewProject primary />} more={<NewInitiative />}><Roadmap /></Frame>} />
    </Routes>
  );
}
