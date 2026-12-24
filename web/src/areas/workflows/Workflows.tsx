import { Plus } from "lucide-react";
import type { ReactNode } from "react";
import { Link, Route, Routes, useParams } from "react-router";
import { useAll } from "../../api/client";
import { t } from "../../text";
import { Loaded, Notice, Page, Row, Rows, Tabs, Tag } from "../../ui";
import { Budgets } from "./Budgets";
import { VersionChecks } from "./Checks";
import { Catalog, OneComponent } from "./Components";
import { ConvertPipelines } from "./Convert";
import { OneDeployment, Targets } from "./Deployments";
import { Machines } from "./Machines";
import { WhereFrom } from "./Origin";
import { OnePreview, Previews } from "./Previews";
import { useFailing } from "./Problems";
import { QuickStart } from "./Quick";
import { OneRun } from "./Run";
import { Secrets } from "./Secrets";
import { UnreliableTests } from "./Tests";
import { Usage } from "./Usage";
import { NewWorkflow, OneWorkflow } from "./Workflow";
import { OneWorkbench, Workbenches } from "./Workbenches";
import { ChoosePlace, PlaceName, inPlace, useWhere } from "./common";
import { WorkflowMark } from "./marks";
import { RunPages } from "./rows";
import "./workflows.css";

const views: Record<string, { name: string; show: () => ReactNode }> = {
  runs: { name: t("Runs"), show: () => <Runs /> },
  all: { name: t("Workflows"), show: () => <All /> },
  components: { name: t("Components"), show: () => <Catalog /> },
  targets: { name: t("Deployments"), show: () => <Targets /> },
  previews: { name: t("Previews"), show: () => <Previews /> },
  workbenches: { name: t("Workbenches"), show: () => <Workbenches /> },
  tests: { name: t("Unreliable tests"), show: () => <UnreliableTests /> },
  machines: { name: t("Machines"), show: () => <Machines /> },
  secrets: { name: t("Secrets"), show: () => <Secrets /> },
  budgets: { name: t("Budgets"), show: () => <Budgets /> },
  usage: { name: t("Usage"), show: () => <Usage /> },
};

/** What is set up once, or looked for now and then. */
const rare = new Set(["components", "previews", "workbenches", "tests", "machines", "secrets", "budgets", "usage"]);

function List(p: { lost?: boolean }) {
  const { view = "runs" } = useParams();
  const where = useWhere();
  const known = !p.lost && Object.hasOwn(views, view) ? views[view] : undefined;
  return (
    <Page
      title={t("Workflows")}
      actions={
        <>
          <ChoosePlace />
          {/* A repository without checks is offered some, which is then what to do first. */}
          <Link className={where?.startsWith("repo:") ? "button" : "button primary"} to={inPlace("/workflows/new", where)}>
            <Plus aria-hidden="true" />
            {t("New workflow")}
          </Link>
        </>
      }
      tabs={
        <Tabs
          label={t("What to show")}
          at={known ? inPlace(`/workflows/${view}`, where) : ""}
          tabs={Object.entries(views).map(([path, x]) => ({ to: inPlace(`/workflows/${path}`, where), name: x.name, rare: rare.has(path) }))}
        />
      }
    >
      {known?.show() ?? (
        <Notice title={t("Not here")}>
          <p>{t("There is nothing at this address. Choose one of the lists above, or find what you were looking for.")}</p>
        </Notice>
      )}
    </Page>
  );
}

function Runs() {
  const place = useWhere();
  const none = (
    <Notice title={t("Nothing has run yet")}>
      <p>{t("A run appears here as soon as a workflow starts, by itself or by hand. Write one, or push one to a repository under .forge/workflows.")}</p>
    </Notice>
  );
  return <RunPages key={place} place={place} empty={place?.startsWith("repo:") ? <QuickStart place={place}>{none}</QuickStart> : none} />;
}

function All() {
  const place = useWhere();
  const read = useAll("workflows.list", place ? { place } : {});
  const failing = useFailing(place);
  const none = (
    <Notice title={t("No workflows here yet")}>
      <p>{t("A workflow does something each time something happens: it tests a push, tells a channel, or gives a ticket to an agent.")}</p>
    </Notice>
  );
  return (
    <Loaded
      read={read}
      empty={(r) => r.items.length === 0 && (place?.startsWith("repo:") ? <QuickStart place={place}>{none}</QuickStart> : none)}
    >
      {(r) => (
        <Rows label={t("Workflows")}>
          {r.items.map((w) => (
            <Row
              key={w.id}
              to={`/workflows/w/${w.id}`}
              title={w.name}
              lead={<span className="workflows-lead"><WorkflowMark status={w.status} /></span>}
              meta={
                <span className="run-meta">
                  {w.about && (
                    <span className="workflows-about" dir="auto">
                      {w.about}
                    </span>
                  )}
                  {failing.has(w.id) && <Tag tone="bad">{t("Fails")}</Tag>}
                  {w.path && <Tag>{t("In the code")}</Tag>}
                  {!place && <PlaceName scope={w.place} />}
                </span>
              }
            />
          ))}
        </Rows>
      )}
    </Loaded>
  );
}

export function Workflows() {
  return (
    <Routes>
      <Route path="origin" element={<WhereFrom />} />
      <Route path="checks/:repo/:commit" element={<VersionChecks />} />
      <Route path="convert" element={<ConvertPipelines />} />
      <Route path="new" element={<NewWorkflow />} />
      <Route path="w/:id" element={<OneWorkflow />} />
      <Route path="w/:id/:tab" element={<OneWorkflow />} />
      <Route path="run/:id" element={<OneRun />} />
      <Route path="component/:id" element={<OneComponent />} />
      <Route path="deployment/:id" element={<OneDeployment />} />
      <Route path="preview/:id" element={<OnePreview />} />
      <Route path="workbench/:id" element={<OneWorkbench />} />
      <Route path=":view" element={<List />} />
      <Route index element={<List />} />
      <Route path="*" element={<List lost />} />
    </Routes>
  );
}
