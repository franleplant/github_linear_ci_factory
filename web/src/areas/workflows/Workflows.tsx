import { Plus } from "lucide-react";
import { type ReactNode, useState } from "react";
import { Link, Route, Routes, useParams } from "react-router";
import { useRead } from "../../api/client";
import type { Run } from "../../api/ops.gen";
import { t } from "../../text";
import { Loaded, More, Notice, Page, Row, Rows, Tabs, Tag, Time } from "../../ui";
import { Budgets } from "./Budgets";
import { OneDeployment, Targets } from "./Deployments";
import { Machines } from "./Machines";
import { OnePreview, Previews } from "./Previews";
import { OneRun } from "./Run";
import { Secrets } from "./Secrets";
import { UnreliableTests } from "./Tests";
import { Usage } from "./Usage";
import { NewWorkflow, OneWorkflow } from "./Workflow";
import { Cause, ChoosePlace, Commit, PlaceName, Took, Untrusted, inPlace, useWhere } from "./common";
import { RunMark, WorkflowMark } from "./marks";
import "./workflows.css";

const views: Record<string, { name: string; show: () => ReactNode }> = {
  runs: { name: t("Runs"), show: () => <Runs /> },
  all: { name: t("Workflows"), show: () => <All /> },
  targets: { name: t("Deployments"), show: () => <Targets /> },
  previews: { name: t("Previews"), show: () => <Previews /> },
  tests: { name: t("Unreliable tests"), show: () => <UnreliableTests /> },
  machines: { name: t("Machines"), show: () => <Machines /> },
  secrets: { name: t("Secrets"), show: () => <Secrets /> },
  budgets: { name: t("Budgets"), show: () => <Budgets /> },
  usage: { name: t("Usage"), show: () => <Usage /> },
};

function List() {
  const { view = "runs" } = useParams();
  const where = useWhere();
  const known = views[view] ? view : "runs";
  return (
    <Page
      title={t("Workflows")}
      actions={
        <>
          <ChoosePlace />
          <Link className="button primary" to={inPlace("/workflows/new", where)}>
            <Plus aria-hidden="true" />
            {t("New workflow")}
          </Link>
        </>
      }
      tabs={
        <Tabs
          label={t("What to show")}
          at={inPlace(`/workflows/${known}`, where)}
          tabs={Object.entries(views).map(([path, x]) => ({ to: inPlace(`/workflows/${path}`, where), name: x.name }))}
        />
      }
    >
      {views[known]?.show()}
    </Page>
  );
}

/** One line for each run, saying what it was about before anything else. */
export function RunRows(p: { runs: Run[]; label: string; place?: boolean }) {
  return (
    <Rows label={p.label}>
      {p.runs.map((r) => (
        <Row
          key={r.id}
          to={`/workflows/run/${r.id}`}
          title={r.name}
          lead={<RunMark run={r} />}
          meta={
            <span className="run-meta">
              <span>
                <Cause run={r} />
              </span>
              {r.contents && <Commit id={r.contents.commit} />}
              {p.place && <PlaceName scope={r.place} />}
              {r.untrusted && <Untrusted />}
              {r.edited && <Tag>{t("Changed on its branch")}</Tag>}
              {r.started_at && <Took from={r.started_at} to={r.ended_at} />}
              <Time at={r.created_at} />
            </span>
          }
        />
      ))}
    </Rows>
  );
}

/** Pages of runs, one under the other. Each stays current by itself. */
export function RunPages(p: { workflow?: string; place?: string | undefined; empty: ReactNode }) {
  const [after, setAfter] = useState<(string | undefined)[]>([undefined]);
  return (
    <>
      {after.map((a, i) => (
        <OnePage key={a ?? "first"} {...p} after={a} {...(i === after.length - 1 ? { onMore: (next: string) => setAfter([...after, next]) } : {})} />
      ))}
    </>
  );
}
function OnePage(p: { workflow?: string; place?: string | undefined; after: string | undefined; empty: ReactNode; onMore?: (next: string) => void }) {
  const read = useRead("runs.list", { ...(p.workflow ? { workflow: p.workflow } : {}), ...(p.place ? { place: p.place } : {}), ...(p.after ? { after: p.after } : {}) });
  return (
    <Loaded read={read}>
      {(r) => (
        <>
          {r.items.length > 0 ? <RunRows label={t("Runs")} runs={r.items} place={!p.workflow && !p.place} /> : !p.after && p.empty}
          {p.onMore && <More next={r.next} busy={read.isFetching} onMore={() => r.next && p.onMore?.(r.next)} />}
        </>
      )}
    </Loaded>
  );
}

function Runs() {
  const place = useWhere();
  return (
    <RunPages
      key={place}
      place={place}
      empty={
        <Notice title={t("Nothing has run yet")}>
          <p>{t("A run appears here as soon as a workflow starts, by itself or by hand. Write one, or push one to a repository under .forge/workflows.")}</p>
        </Notice>
      }
    />
  );
}

function All() {
  const place = useWhere();
  const read = useRead("workflows.list", place ? { place } : {});
  return (
    <Loaded
      read={read}
      empty={(r) =>
        r.items.length === 0 && (
          <Notice title={t("No workflows here yet")}>
            <p>{t("A workflow does something each time something happens: it tests a push, tells a channel, or gives a ticket to an agent.")}</p>
          </Notice>
        )
      }
    >
      {(r) => (
        <Rows label={t("Workflows")}>
          {r.items.map((w) => (
            <Row
              key={w.id}
              to={`/workflows/w/${w.id}`}
              title={w.name}
              lead={<WorkflowMark status={w.status} />}
              meta={
                <span className="run-meta">
                  {w.about && (
                    <span className="about" dir="auto">
                      {w.about}
                    </span>
                  )}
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
      <Route path="new" element={<NewWorkflow />} />
      <Route path="w/:id" element={<OneWorkflow />} />
      <Route path="w/:id/:tab" element={<OneWorkflow />} />
      <Route path="run/:id" element={<OneRun />} />
      <Route path="run/:id/:tab" element={<OneRun />} />
      <Route path="deployment/:id" element={<OneDeployment />} />
      <Route path="preview/:id" element={<OnePreview />} />
      <Route path=":view" element={<List />} />
      <Route path="*" element={<List />} />
    </Routes>
  );
}
