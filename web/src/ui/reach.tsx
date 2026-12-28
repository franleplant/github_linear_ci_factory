import { Link } from "react-router";
import { useRead } from "../api/client";
import type { ReachPlace, ReleasedPlace } from "../api/ops.gen";
import { rich, t } from "../text";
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

/** Which version has it, or that none has it yet. */
function OneRelease(p: { of: ReleasedPlace }) {
  const { repo, release: r } = p.of;
  if (!r)
    return (
      <StatusMark mark="empty" tone="wait">
        {t("Waits for the next release")}
      </StatusMark>
    );
  const tag = (
    <Link to={`/at/release:${repo}/${r.id}`}>
      <bdi>{r.tag}</bdi>
    </Link>
  );
  const when = <Time at={r.at} />;
  return (
    <StatusMark mark={r.early ? "half" : "done"} tone={r.early ? "wait" : "good"}>
      {r.early ? rich("In the early version {tag} since {when}", { tag, when }) : rich("Released in {tag} {when}", { tag, when })}
    </StatusMark>
  );
}

/** Whether what was merged runs where people depend on it. Merged work is not there for them before that. Nothing, where nothing is deployed. */
export function Reaches(p: { subject: string; when?: boolean }) {
  const { data } = useRead("deployments.reach", { about: p.subject }, p.when !== false);
  const versions = useRead("code.released_in", { about: p.subject }, p.when !== false).data?.places ?? [];
  if (!data?.places.length && versions.length === 0) return null;
  return (
    <span className="reaches">
      {data?.places.map((x) => (
        <OnePlace key={`${x.place}/${x.target}`} of={x} />
      ))}
      {versions.map((x) => (
        <OneRelease key={x.repo} of={x} />
      ))}
    </span>
  );
}
