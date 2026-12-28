// What the evidence of a change comes to, in a few words, wherever the change is listed.
import { useRead } from "../api/client";
import type { EvidenceBrief } from "../api/ops.gen";
import { plural, t } from "../text";
import { type Mark, StatusMark, type Tone } from "./status";

/** The most that the server answers about at a time. A page of a list has no more. */
const MOST = 50;
/** For each of these changes, such as `pull:12`, once it is known and if the reader can see it. */
export function useBrief(on: (string | undefined)[]): (EvidenceBrief | undefined)[] {
  const asked = on.filter((x) => x !== undefined).slice(0, MOST);
  const items = useRead("evidence.brief", { on: asked }, asked.length > 0).data?.items ?? [];
  return on.map((x) => items.find((b) => b.on === x));
}
/** Everything it claims is supported, and no check became weaker. */
export const holdsUp = (b: EvidenceBrief): boolean => b.good && b.disputed === 0;
/** The worst that someone should know before they open it. */
export function shows(b: EvidenceBrief): { mark: Mark; tone?: Tone; name: string } {
  if (b.failing > 0) return { mark: "failed", tone: "bad", name: plural(b.failing, { one: "{n} claim fails", other: "{n} claims fail" }) };
  if (b.weakened > 0) return { mark: "warn", tone: "wait", name: plural(b.weakened, { one: "{n} check weakened", other: "{n} checks weakened" }) };
  if (b.claims + b.claims_not_shown === 0) return { mark: "empty", name: t("No claims") };
  if (b.disputed > 0) return { mark: "warn", tone: "wait", name: plural(b.disputed, { one: "{n} claim disputed", other: "{n} claims disputed" }) };
  if (b.idle && b.supported === b.claims) return { mark: "warn", tone: "wait", name: b.claims === 1 ? t("Its test passes without the change too") : plural(b.idle, { one: "{n} claim passes without the change too", other: "{n} claims pass without the change too" }) };
  if (b.supported < b.claims) return { mark: "paused", tone: "wait", name: b.claims === 1 ? t("No evidence for its claim") : t("{n} of {all} claims supported", { n: b.supported, all: b.claims }) };
  if (b.claims_not_shown > 0) return { mark: "paused", tone: "wait", name: plural(b.claims_not_shown, { one: "{n} claim you cannot see", other: "{n} claims you cannot see" }) };
  return { mark: "done", tone: "good", name: plural(b.claims, { one: "{n} claim supported", other: "{n} claims supported" }) };
}
/** With `short`, for a list, where numbers below each other are compared at a glance. */
export function Shows(p: { brief: EvidenceBrief; short?: boolean }) {
  const { name, ...how } = shows(p.brief);
  const { failing, weakened, disputed, supported, claims } = p.brief;
  if (!p.short || failing + weakened + disputed > 0 || claims < 2 || supported >= claims) return <StatusMark {...how}>{name}</StatusMark>;
  return (
    <StatusMark {...how}>
      <span aria-hidden="true" title={name}>
        {t("{n}/{all} claims", { n: supported, all: claims })}
      </span>
      <span className="unseen">{name}</span>
    </StatusMark>
  );
}
