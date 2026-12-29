import { Navigate, Route, Routes, useParams } from "react-router";
import { Nowhere } from "../../ui";
import { Alone } from "./Alone";
import { AskedList } from "./Asked";
import { Approvals, OneApproval } from "./Approvals";
import { BetweenList, OneExchange } from "./Between";
import { EditAgent, NewAgent } from "./Editor";
import { FlagList, OneFlag } from "./Flags";
import { Flow } from "./Flow";
import { OneAgent } from "./List";
import { CirclesList } from "./Circles";
import { LimitList } from "./Limits";
import { Mine } from "./Mine";
import { OneMove } from "./Moved";
import { Improvement } from "./Improve";
import { Models } from "./Models";
import { OneComparison, WorkflowResults } from "./Compare";
import { Connections, OneConnection } from "./Connections";
import { Ready } from "./Ready";
import { AgentList } from "./Roster";
import { OneRule, RuleList } from "./Rules";
import { OneCorrection } from "./Corrections";
import { SpotChecks } from "./SpotChecks";
import { OneTrouble } from "./Trouble";
import { OneSteering } from "./Steering";
import "./agents.css";

/** Workflows are made and changed on their own pages. This keeps the addresses from before. */
function ToWorkflow() {
  const { id = "" } = useParams();
  return <Navigate to={id === "new" ? "/workflows/new" : `/workflows/w/${id}/text`} replace />;
}

export function Agents() {
  return (
    <Routes>
      <Route index element={<Flow />} />
      <Route path="run/:run" element={<Flow />} />
      <Route path="all" element={<AgentList />} />
      <Route path="alone" element={<Alone />} />
      <Route path="asked" element={<AskedList />} />
      <Route path="circles" element={<CirclesList />} />
      <Route path="limits" element={<LimitList />} />
      <Route path="new" element={<NewAgent />} />
      <Route path="a/:id" element={<OneAgent />} />
      <Route path="a/:id/edit" element={<EditAgent />} />
      <Route path="flags" element={<FlagList />} />
      <Route path="flags/:which" element={<FlagList />} />
      <Route path="flag/:id" element={<OneFlag />} />
      <Route path="mine" element={<Mine />} />
      <Route path="moved/:id" element={<OneMove />} />
      <Route path="checks" element={<SpotChecks />} />
      <Route path="correction/:id" element={<OneCorrection />} />
      <Route path="trouble/:id" element={<OneTrouble />} />
      <Route path="between" element={<BetweenList />} />
      <Route path="between/:id" element={<OneExchange />} />
      <Route path="steering/:id" element={<OneSteering />} />
      <Route path="rules" element={<RuleList />} />
      <Route path="rule/:id" element={<OneRule />} />
      <Route path="approvals" element={<Approvals />} />
      <Route path="approval/:id" element={<OneApproval />} />
      <Route path="improve/:draft" element={<Improvement />} />
      <Route path="compare/:id" element={<OneComparison />} />
      <Route path="workflow/:id" element={<WorkflowResults />} />
      <Route path="w/:id" element={<ToWorkflow />} />
      <Route path="ready" element={<Ready />} />
      <Route path="connections" element={<Connections />} />
      <Route path="connections/:id" element={<OneConnection />} />
      <Route path="models" element={<Models />} />
      <Route path="*" element={<Nowhere />} />
    </Routes>
  );
}
