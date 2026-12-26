// Comments on lines that wait for the review they go with, so that whoever wrote the change hears of
// everything at once. Until then only their author sees them.
import { useState } from "react";
import { Link } from "react-router";
import { useRead } from "../../api/client";
import type { ChangedLinesAt, KeptComment, PullRequest } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { Act, CodeSnippet, Said, StatusMark } from "../../ui";
import { StartComment } from "./Comments";
import { tabOf } from "./state";

export const useKeptComments = (pull: number): KeptComment[] => useRead("pulls.kept_comments", { pull }).data?.comments ?? [];

const place = (on: ChangedLinesAt): string => {
  const s = on.side === "before" ? "L" : "R";
  return `${on.path}:${s}${on.from}-${s}${on.to}`;
};
const linesOf = (on: ChangedLinesAt): string => (on.from === on.to ? t("line {n}", { n: on.from }) : t("lines {from} to {to}", { from: on.from, to: on.to }));

/** One of them, under the lines it is about. */
export function KeptBox(p: { pull: PullRequest; comment: KeptComment; away?: boolean }) {
  const { pull, comment: c } = p;
  const [editing, setEditing] = useState(false);
  if (editing) return <StartComment pull={pull} path={c.on.path} range={c.on} text={c.suggestion ?? ""} forReview instead={c} onDone={() => setEditing(false)} />;
  return (
    <article className="thread kept" aria-label={t("Comment that is not sent yet")}>
      <p className="pulls-byline">
        <StatusMark mark="dashed">{t("Goes out with your review")}</StatusMark>
        {p.away && <span className="muted small">{c.on.head === pull.head ? linesOf(c.on) : t("{lines} of an earlier version", { lines: linesOf(c.on) })}</span>}
      </p>
      {c.text && <Said text={c.text} lines />}
      {c.suggestion != null && (
        <div className="suggestion">
          <p className="small muted">{c.suggestion === "" ? t("Suggests taking these lines out") : t("Suggests this instead")}</p>
          {c.suggestion !== "" && <CodeSnippet text={c.suggestion} language={c.on.path} />}
        </div>
      )}
      <div className="actions">
        <button type="button" className="button" onClick={() => setEditing(true)}>
          {t("Edit")}
        </button>
        <Act op="pulls.drop_comment" input={{ pull: pull.id, comment: c.id }} label={t("Remove")} done={t("Removed")} undo={() => ({ op: "pulls.keep_comment", input: { pull: pull.id, on: c.on, text: c.text ?? "", suggestion: c.suggestion ?? null } })} />
      </div>
    </article>
  );
}

/** On every part of the pull request, so that nobody leaves believing that the author has read them. */
export function NotSent(p: { pull: PullRequest }) {
  const { pull } = p;
  const kept = useKeptComments(pull.id);
  if (kept.length === 0) return null;
  return (
    <div className="pulls-own" role="status">
      <details className="pulls-unsent">
        <summary>
          <StatusMark mark="dashed" tone="wait">
            {plural(kept.length, { one: "{n} comment of yours is not sent yet", other: "{n} comments of yours are not sent yet" })}
          </StatusMark>
        </summary>
        <ul className="plain">
          {kept.map((c) => (
            <li key={c.id}>
              <Link to={tabOf(pull.id, "code", `#${encodeURIComponent(place(c.on))}`)}>
                <span className="mono" dir="ltr">
                  {c.on.path}
                </span>{" "}
                {linesOf(c.on)}
              </Link>
              <span className="one-line muted" dir="auto">
                {(c.text || c.suggestion || "").split("\n")[0]}
              </span>
            </li>
          ))}
        </ul>
      </details>
      <Act op="pulls.remark" input={{ pull: pull.id, head: pull.head, with_kept: true }} label={t("Send them now")} done={t("Sent")} />
    </div>
  );
}
