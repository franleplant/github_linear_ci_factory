import { useRead } from "../api/client";
import type { ReachPlace } from "../api/ops.gen";
import { rich } from "../text";
import { StatusMark } from "./status";
import { Reference } from "./things";
import { Time } from "./time";

function OnePlace(p: { of: ReachPlace }) {
  const { target, state, deployment, at } = p.of;
  const where = <bdi>{target}</bdi>;
  if (state === "live")
    return (
      <StatusMark mark="done" tone="good">
        {at ? rich("Live on {where} since {when}", { where, when: <Time at={at} /> }) : rich("Live on {where}", { where })}
      </StatusMark>
    );
  return (
    <>
      <StatusMark mark={state === "on_its_way" ? "half" : "empty"} tone="wait">
        {state === "on_its_way" ? rich("On its way to {where}", { where }) : rich("Not on {where} yet", { where })}
      </StatusMark>
      {deployment && <Reference subject={`deployment:${deployment}`} plain />}
    </>
  );
}

/** Whether what was merged runs where people depend on it. Merged work is not there for them before that. Nothing, where nothing is deployed. */
export function Reaches(p: { subject: string; when?: boolean }) {
  const { data } = useRead("deployments.reach", { about: p.subject }, p.when !== false);
  if (!data?.places.length) return null;
  return (
    <span className="reaches">
      {data.places.map((x) => (
        <OnePlace key={`${x.place}/${x.target}`} of={x} />
      ))}
    </span>
  );
}
