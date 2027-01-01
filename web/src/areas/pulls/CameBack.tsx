// What came of it when someone asked for changes and is asked to look again: whether anything changed, and which of
// their comments nobody answered (PR-5).
import { Link } from "react-router";
import { useRead } from "../../api/client";
import type { CameBack as Came } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { Said, StatusMark } from "../../ui";
import { tabOf } from "./state";

/** So often is more than the usual back and forth. */
const OFTEN = 3;

/** It is not what they asked for, or not yet, as far as that can be told without reading it. */
export const isDoubtful = (b: Came | null | undefined): boolean => b != null && (b.unchanged || b.untouched.length > 0 || b.times >= OFTEN);

const left = (n: number) => plural(n, { one: "{n} of your comments not answered", other: "{n} of your comments not answered" });

/** What to know first. With a pull request, it leads to the first comment that nobody answered. */
export function CameBackWith(p: { of: Came; pull?: number }) {
  const { unchanged, untouched, times } = p.of;
  const [first] = untouched;
  return (
    <>
      {unchanged ? (
        <StatusMark mark="warn" tone="wait">
          {t("Nothing changed since you sent it back")}
        </StatusMark>
      ) : (
        first !== undefined && (
          <StatusMark mark="warn" tone="wait">
            {p.pull === undefined ? left(untouched.length) : <Link to={tabOf(p.pull, "conversation", `#comment-${first}`)}>{left(untouched.length)}</Link>}
          </StatusMark>
        )
      )}
      {times >= OFTEN && (
        <StatusMark mark="warn" tone="wait">
          {plural(times, { one: "Sent back {n} time", other: "Sent back {n} times" })}
        </StatusMark>
      )}
    </>
  );
}

/** Their own words, to hold the change against. */
export function YouAsked(p: { of: Came }) {
  if (!p.of.text.trim()) return null;
  return (
    <div className="you-asked">
      <p className="muted small">{t("You asked for this")}</p>
      <Said text={p.of.text} />
    </div>
  );
}

/** Whether an agent goes on with what this review asked for. */
export function GoesOn(p: { pull: number; review: number }) {
  const all = useRead("pulls.requests", { pull: p.pull }).data?.requests ?? [];
  const last = all.findLast((r) => typeof r.about === "object" && "review" in r.about && r.about.review === p.review);
  if (last?.state !== "asked") return null;
  if (last.not_started || last.stopped) {
    return (
      <StatusMark mark="warn" tone="wait">
        {last.not_started ? t("Its agent could not begin") : t("Its agent stopped without a new version")}
      </StatusMark>
    );
  }
  return (
    <StatusMark mark="half" tone="active">
      {last.run ? t("Its agent is at work on it") : t("Its agent was asked")}
    </StatusMark>
  );
}
