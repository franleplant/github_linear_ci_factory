// How pull requests look wherever they appear, and what they still need in few words.
import type { FileKind, Listed, Needed, NeededFrom, PullRequest, Subject, Verdict } from "../../api/ops.gen";
import { useRead } from "../../api/client";
import { fromServer, plural, t } from "../../text";
import { By, type Mark, Row, Rows, StatusMark, Tag, type Tone, Who } from "../../ui";
import type { Detail } from "./types";

export const home = (id: number): string => `/pulls/${id}`;
export const tabOf = (id: number, tab: string, query = ""): string => `/pulls/${id}/${tab}${query}`;

const states: Record<PullRequest["state"], { mark: Mark; name: string; tone?: Tone }> = {
  draft: { mark: "dashed", name: t("Draft") },
  open: { mark: "half", name: t("In review"), tone: "active" },
  queued: { mark: "half", name: t("In the merge queue"), tone: "active" },
  merged: { mark: "done", name: t("Merged"), tone: "good" },
  closed: { mark: "crossed", name: t("Closed") },
};

/** Where it is. While it is open, whether the next step is its author's. */
export function PullMark(p: { pull: Pick<PullRequest, "state" | "needs_work"> }) {
  if (p.pull.state === "open" && p.pull.needs_work)
    return (
      <StatusMark mark="paused" tone="wait">
        {t("Needs work")}
      </StatusMark>
    );
  const { mark, name, tone } = states[p.pull.state];
  return (
    <StatusMark mark={mark} {...(tone ? { tone } : {})}>
      {name}
    </StatusMark>
  );
}
export const isFinished = (x: Pick<PullRequest, "state">): boolean => x.state === "merged" || x.state === "closed";

export const waitsOn: Record<NeededFrom, string> = {
  author: t("Waits on its author"),
  reviewers: t("Waits on reviewers"),
  writer: t("Waits on someone who can write here"),
  manager: t("Waits on someone who manages the repository"),
  checks: t("Waits on checks"),
  others: t("Waits on something else"),
};
export const needMark = (n: Needed): { mark: Mark; tone: Tone } =>
  ["conflicts", "check_failed", "branch_gone", "commits", "left_queue"].includes(n.what)
    ? { mark: "failed", tone: "bad" }
    : n.waits === "checks"
      ? { mark: "half", tone: "active" }
      : { mark: "paused", tone: "wait" };

/** The answer to "can this merge?", in one line. */
export function Verdictline(p: { detail: Detail }) {
  const { needed, pull, needs_queue } = p.detail;
  if (isFinished(pull)) return null;
  const first = needed[0];
  if (!first)
    return (
      <StatusMark mark="done" tone="good">
        {pull.state === "queued" ? t("The merge queue is testing it") : needs_queue ? t("Nothing is missing. It can go into the merge queue") : t("Nothing is missing. It can merge")}
      </StatusMark>
    );
  return (
    <StatusMark {...needMark(first)}>
      {fromServer(first.text)} {needed.length > 1 && <span className="muted">{plural(needed.length - 1, { one: "And {n} more thing.", other: "And {n} more things." })}</span>}
    </StatusMark>
  );
}

export const verdicts: Record<Verdict, { mark: Mark; tone?: Tone; name: string }> = {
  approve: { mark: "done", tone: "good", name: t("Approved") },
  request_changes: { mark: "failed", tone: "bad", name: t("Asked for changes") },
  comment: { mark: "empty", name: t("Reviewed without a verdict") },
};

export const kinds: Record<FileKind, string> = {
  rules: t("Decides how changes are judged"),
  code: t("Code"),
  settings: t("Settings"),
  test: t("Tests"),
  docs: t("Documents"),
  generated: t("Written by programs"),
};

export const isMember = (s: Subject): s is { member: string } => "member" in s;
export const same = (a: Subject, b: Subject): boolean => JSON.stringify(a) === JSON.stringify(b);
export function Party(p: { who: Subject }) {
  const teams = useRead("access.teams", {}, !isMember(p.who)).data;
  if (isMember(p.who)) return <Who id={p.who.member} />;
  const scope = `team:${p.who.team}`;
  return <bdi>{teams?.items.find((x) => x.scope === scope)?.name ?? t("A team")}</bdi>;
}

export function PullRows(p: { label: string; items: Listed[]; repo?: boolean }) {
  return (
    <Rows label={p.label}>
      {p.items.map(({ pull, repo_name, approvals, changes_requested }) => (
        <Row
          key={pull.id}
          lead={<span className="mono muted tabular">#{pull.id}</span>}
          title={pull.title}
          to={home(pull.id)}
          meta={
            <span className="pull-meta">
              {p.repo !== false && <bdi className="mono">{repo_name}</bdi>}
              <By of={pull.author} />
              {pull.state === "open" && approvals > 0 && <Tag tone="good">{plural(approvals, { one: "{n} approval", other: "{n} approvals" })}</Tag>}
              {pull.state === "open" && changes_requested && <Tag tone="bad">{t("Changes requested")}</Tag>}
              {pull.auto && !isFinished(pull) && <Tag tone="active">{t("Merges when ready")}</Tag>}
            </span>
          }
          status={<PullMark pull={pull} />}
        />
      ))}
    </Rows>
  );
}
