// How a merged pull request came to merge, kept for good (PR-17).
import { Link } from "react-router";
import { useRead } from "../../api/client";
import type { MergeCondition } from "../../api/ops.gen";
import { plural, rich, t } from "../../text";
import { By, Reaches, Reference, Section, StatusMark, Tag, Time, Who } from "../../ui";
import type { Detail } from "./types";

function Condition(p: { what: MergeCondition; waived: boolean }) {
  const { what } = p;
  if (p.waived && typeof what === "object") {
    if ("approvals" in what)
      return <>{plural(what.approvals.asked, { one: "{n} approval was asked for, and was not there", other: "{n} approvals were asked for, and not all of them were there" })}</>;
    if ("evidence" in what) return t("A rule asked for evidence that was not there");
  }
  if (what === "queue") return t("The merge queue tested it together with what was ahead of it");
  if ("checks" in what)
    return (
      <>
        {t("These checks passed on exactly the files that merged:")}{" "}
        {what.checks.passed.map((c) => (
          <span key={c.check}>
            <span className="mono">{c.check}</span> <Reference subject={`run:${c.run}`} plain />{" "}
          </span>
        ))}
      </>
    );
  if ("approvals" in what)
    return (
      <>
        {plural(what.approvals.asked, { one: "{n} approval was needed. Given by", other: "{n} approvals were needed. Given by" })}{" "}
        {what.approvals.given.map((g) => (
          <span key={g.review}>
            <By of={g.by} /> {g.asked_for_it && <Tag tone="wait">{t("Asked for this work")}</Tag>}{" "}
          </span>
        ))}
      </>
    );
  if ("evidence" in what) return plural(what.evidence.shown.length, { one: "The evidence it needed was there: {n} item", other: "The evidence it needed was there: {n} items" });
  if ("rules_accepted" in what) return <>{rich("{who} accepted what it changes about how changes are judged", { who: <By of={what.rules_accepted.by} /> })}</>;
  if ("unattended" in what) return <>{rich("The policy for merging without a person covered it. {who} turned that on", { who: <By of={what.unattended.set_by} /> })}</>;
  return <>{rich("{who} accepted its content, which came from outside", { who: <Who id={what.content_accepted.by} /> })}</>;
}

/** What went wrong with it, as someone said on the page of a ticket. */
function Brought(p: { pull: number }) {
  const tickets = useRead("tickets.brought_by", { pull: p.pull }).data?.tickets ?? [];
  if (tickets.length === 0) return null;
  return (
    <p className="reaches finger">
      <StatusMark mark="warn" tone="wait">
        {t("Said to have brought")}
      </StatusMark>
      {tickets.map((x) => (
        <Reference key={x} subject={x} plain />
      ))}
    </p>
  );
}
export function WhyMerged(p: { detail: Detail }) {
  const { landed, repo, into } = p.detail.pull;
  const name = useRead("code.repository", { repo }, landed != null).data?.name;
  if (!landed) return null;
  const by = <By of={landed.by} />;
  return (
    <Section title={t("Why it merged")}>
      <p className="pulls-sentence">
        {landed.automatic
          ? rich("It merged into {branch} by itself once nothing was missing, as {who} had asked", { branch: <span className="mono">{into}</span>, who: by })
          : rich("{who} merged it into {branch}", { branch: <span className="mono">{into}</span>, who: by })}{" "}
        <Time at={landed.at} />{" "}
        {name && (
          <Link className="mono" to={`/code/${encodeURIComponent(name)}/commit/${landed.commit}`}>
            {landed.commit.slice(0, 9)}
          </Link>
        )}
      </p>
      <Reaches subject={`pull:${p.detail.pull.id}`} />
      <Brought pull={p.detail.pull.id} />
      {landed.bypass && (
        <p className="let-through">
          <StatusMark mark="warn" tone="wait">
            {rich("{who} let it through without everything that was asked for: {reason}", { who: <By of={landed.bypass.by} />, reason: <bdi key="r">{landed.bypass.reason}</bdi> })}
          </StatusMark>
        </p>
      )}
      <ul className="conditions">
        {landed.met.map((m, i) => (
          <li key={i}>
            <StatusMark mark={m.waived ? "warn" : "done"} tone={m.waived ? "wait" : "good"}>
              {m.waived && <strong>{t("Waived.")} </strong>}
              <Condition what={m.what} waived={m.waived === true} />
            </StatusMark>
          </li>
        ))}
        {landed.met.length === 0 && <li className="muted">{t("No rule asked for anything on this branch.")}</li>}
      </ul>
    </Section>
  );
}
