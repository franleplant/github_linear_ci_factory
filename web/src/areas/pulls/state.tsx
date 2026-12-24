// How pull requests look wherever they appear, and what they still need in few words.
import { Link } from "react-router";
import type { FileKind, Listed, Needed, NeededFrom, PullRequest, Subject, Verdict } from "../../api/ops.gen";
import { plainly, useAll } from "../../api/client";
import { plural, t } from "../../text";
import { By, type Mark, Rows, Shows, StatusMark, Tag, Time, type Tone, Who, WishMark, holdsUp, shows, useBrief } from "../../ui";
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
/** With `waits`, an open one says what it waits for, which is more than that it is in review. */
export function PullMark(p: { pull: Pick<PullRequest, "state" | "needs_work" | "waits_for">; waits?: boolean }) {
  const { waits_for: next } = p.pull;
  if (p.waits && p.pull.state === "open" && next)
    return (
      <StatusMark mark={p.pull.needs_work ? "paused" : states.open.mark} tone="wait">
        <span dir="auto">
          {plainly(next.text)} {next.more > 0 && plural(next.more, { one: "And {n} more thing.", other: "And {n} more things." })}
        </span>
      </StatusMark>
    );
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

/** What the evidence of each of these comes to, in the same order. Only of those that are open. */
export function useBriefs(pulls: Pick<PullRequest, "id" | "state">[]) {
  return useBrief(pulls.map((x) => (isFinished(x) ? undefined : `pull:${x.id}`)));
}

/** The answer to "can this merge?", in one line. A good sign only if its evidence is one too. */
export function Verdictline(p: { detail: Detail }) {
  const { needed, pull, needs_queue } = p.detail;
  const [brief] = useBriefs([pull]);
  if (isFinished(pull)) return null;
  const said = brief && shows(brief);
  const first = needed[0];
  if (!first && pull.state === "queued") return <StatusMark mark="half" tone="active">{t("The merge queue is testing it")}</StatusMark>;
  if (!first && (!brief || !holdsUp(brief)))
    return (
      <StatusMark mark={said?.mark ?? "half"} {...(said?.tone ? { tone: said.tone } : {})}>
        {t("No rule holds it back.")} {said && <span className="muted">{said.name}</span>}
      </StatusMark>
    );
  if (!first)
    return (
      <StatusMark mark="done" tone="good">
        {needs_queue ? t("Nothing is missing. It can go into the merge queue") : t("Nothing is missing. It can merge")}
      </StatusMark>
    );
  return (
    <StatusMark {...needMark(first)}>
      {plainly(first.text)} {needed.length > 1 && <span className="muted">{plural(needed.length - 1, { one: "And {n} more thing.", other: "And {n} more things." })}</span>}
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
  const teams = useAll("access.teams", {}, !isMember(p.who)).data;
  if (isMember(p.who)) return <Who id={p.who.member} />;
  const scope = `team:${p.who.team}`;
  return <bdi>{teams?.items.find((x) => x.scope === scope)?.name ?? t("A team")}</bdi>;
}

/** Pull requests in columns that line up: where each is, what it is, and who it is from. */
export function PullRows(p: { label: string; items: Listed[]; repo?: boolean }) {
  const briefs = useBriefs(p.items.map((x) => x.pull));
  return (
    <Rows label={p.label} className="pull-rows">
      {p.items.map(({ pull, repo_name, approvals, changes_requested }, i) => (
        <li className="row" key={pull.id}>
          <span className="mono muted">#{pull.id}</span>
          <span className="pull-title">
            <Link className="row-main" to={home(pull.id)}>
              <span className="name" dir="auto">
                {pull.title}
              </span>
            </Link>
            {briefs[i] && <Shows brief={briefs[i]} />}
            {pull.state === "open" && approvals > 0 && <Tag tone="good">{plural(approvals, { one: "{n} approval", other: "{n} approvals" })}</Tag>}
            {pull.state === "open" && changes_requested && <Tag tone="bad">{t("Changes requested")}</Tag>}
            {pull.state !== "closed" && <WishMark subject={`pull:${pull.id}`} />}
            {pull.auto && !isFinished(pull) && <Tag tone="active">{t("Merges when ready")}</Tag>}
          </span>
          <span className="pull-repo mono muted">{p.repo !== false && <bdi>{repo_name}</bdi>}</span>
          <span className="pull-by">
            {/* The run it came from is on its page. Here it would leave no room for the name. */}
            <By of={{ ...pull.author, run: null }} />
          </span>
          <PullMark pull={pull} waits />
          <span className="pull-age muted">
            <Time at={pull.closed_at ?? pull.created_at} style="age" />
          </span>
        </li>
      ))}
    </Rows>
  );
}
