// Evidence where someone shares it, such as in a conversation (EV-24).
import { useRead } from "../../api/client";
import { ResultLine } from "./Result";
import { Scene, alone } from "./Scenes";
import { Steps } from "./Steps";
import { Headline } from "./strength";
import "./evidence.css";

/** A recording plays where it is shared, and a failing case can be read there. */
export function SharedResult(p: { id: string }) {
  const r = useRead("evidence.get", { evidence: p.id }).data?.result;
  if (!r) return null;
  const scene = alone(r);
  return (
    <div className="shared">
      <ResultLine of={r} strength />
      {scene && <Scene scene={scene} subject={`evidence:${p.id}`} bare />}
      {r.counterexample && <Steps found={r.counterexample} aside />}
    </div>
  );
}

/** How a claim stands on the main branch now, not when it was shared. */
export function SharedClaim(p: { id: string }) {
  const repo = useRead("evidence.claim_history", { claim: p.id }).data?.repo ?? "";
  const now = useRead("evidence.properties", { repo }, repo !== "").data?.properties.find((x) => x.claim.id === p.id);
  if (!now) return null;
  return (
    <div className="shared">
      <Headline standing={now.standing} />
    </div>
  );
}
