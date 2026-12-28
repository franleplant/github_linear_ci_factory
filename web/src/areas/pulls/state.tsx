// How pull requests look wherever they appear, and what they still need in few words.
import type { ReactNode } from "react";
import { Link } from "react-router";
import type { EvidenceBrief, FileKind, Listed, Needed, NeededFrom, PullRequest, Subject, Verdict } from "../../api/ops.gen";
import { plainly, useAll } from "../../api/client";
import { number, plural, t } from "../../text";
import { By, Counts, Facts, type Mark, Peek, Rows, Shows, StatusMark, Tag, Time, type Tone, Who, WishMark, holdsUp, shows, useBrief, usePrefs } from "../../ui";
import { Careful } from "./Sitting";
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
export function PullMark(p: { pull: Pick<PullRequest, "state" | "needs_work" | "waits_for">; waits?: boolean; /** Without how much more there is. */ first?: boolean }) {
  const { waits_for: next } = p.pull;
  if (p.waits && p.pull.state === "open" && next)
    return (
      <StatusMark mark={p.pull.needs_work ? "paused" : states.open.mark} tone="wait">
        <span dir="auto">
          {plainly(next.text)} {!p.first && next.more > 0 && plural(next.more, { one: "And {n} more thing.", other: "And {n} more things." })}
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
  const { failing, needed, pull, needs_queue } = p.detail;
  const [brief] = useBriefs([pull]);
  if (isFinished(pull)) return null;
  const said = brief && shows(brief);
  const first = needed[0];
  if (!first && pull.state === "queued") return <StatusMark mark="half" tone="active">{t("The merge queue is testing it")}</StatusMark>;
  if (!first && failing.length > 0)
    return (
      <StatusMark mark="failed" tone="bad">
        {failing.length === 1 ? t("{check} failed.", { check: failing[0] ?? "" }) : plural(failing.length, { one: "{n} check failed.", other: "{n} checks failed." })} <span className="muted">{t("No rule asks for it, so it can merge.")}</span>
      </StatusMark>
    );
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

const waitFor = (x: Listed): string => (x.pull.state === "open" && x.pull.waits_for ? x.pull.waits_for.text : x.pull.state);
/** The same, under what they wait for, so that it is said once. What only a few wait for comes first. */
export function PullsByWait(p: { label: string; items: Listed[] }) {
  const { full } = usePrefs();
  const groups = new Map<string, Listed[]>();
  for (const x of p.items) groups.set(waitFor(x), [...(groups.get(waitFor(x)) ?? []), x]);
  if (full || p.items.length < 4 || groups.size > p.items.length / 2) return <PullRows {...p} />;
  const repo = new Set(p.items.map((x) => x.repo_name)).size > 1;
  return [...groups]
    .sort(([, a], [, b]) => a.length - b.length)
    .map(([why, items]) => (
      <section key={why} className="grouped">
        <header>
          <h2>{items[0] && <PullMark pull={items[0].pull} waits first />}</h2>
          <span className="muted">{number(items.length)}</span>
        </header>
        <PullRows label={p.label} items={items} repo={repo} said />
      </section>
    ));
}

/** What the list leaves out of a pull request, for whoever stays on it. */
function MoreOf(p: { of: Listed; brief: EvidenceBrief | undefined }) {
  const { pull, repo_name, approvals, size } = p.of;
  return (
    <Facts
      facts={[
        [t("Status"), <PullMark key="state" pull={pull} waits />],
        ...(p.brief ? [[t("Evidence"), <Shows key="brief" brief={p.brief} />] as [string, ReactNode]] : []),
        ...(approvals > 0 ? [[t("Reviews"), plural(approvals, { one: "{n} approval", other: "{n} approvals" })] as [string, ReactNode]] : []),
        ...(size ? [[t("Size"), <Counts key="size" added={size.added} removed={size.removed} />] as [string, ReactNode]] : []),
        [t("Repository"), <bdi key="repo">{repo_name}</bdi>],
        [t("Opened"), <Time key="at" at={pull.created_at} />],
      ]}
    />
  );
}

/** Pull requests in columns that line up: where each is, what it is, and who it is from. `said`: where they stand is above them. */
export function PullRows(p: { label: string; items: Listed[]; repo?: boolean; said?: boolean; /** They wait for whoever looks, so that needs no other word, and how long they wait and how much there is to read does. */ waiting?: boolean }) {
  const briefs = useBriefs(p.items.map((x) => x.pull));
  const { full } = usePrefs();
  // Which repository it is in says something only where there are several.
  const repo = p.repo ?? (full || new Set(p.items.map((x) => x.repo_name)).size > 1);
  return (
    <Rows label={p.label} className={full ? "pull-rows" : `pull-rows few${p.said || p.waiting ? " plain-state" : ""}${p.waiting ? " aged" : ""}`}>
      {p.items.map((x, i) => {
        const { pull, repo_name, approvals, changes_requested } = x;
        return (
          <li className="row" key={pull.id}>
            <span className="mono muted">#{pull.id}</span>
            <span className="pull-title">
              <Link className="row-main" to={home(pull.id)}>
                <span className="name" dir="auto">
                  {pull.title}
                </span>
              </Link>
              {/* Good evidence is what everyone expects, so a short list says only where it is not. */}
              {p.waiting && <Careful of={x} />}
              {briefs[i] && (full || (pull.state === "open" && pull.reverts == null && !holdsUp(briefs[i]) && !(p.waiting && x.weight?.risk === "low" && briefs[i].claims + briefs[i].claims_not_shown === 0))) && <Shows brief={briefs[i]} short={!full} />}
              {full && pull.state === "open" && approvals > 0 && <Tag tone="good">{plural(approvals, { one: "{n} approval", other: "{n} approvals" })}</Tag>}
              {p.waiting && pull.versions > 1 && <Tag>{t("Version {n}", { n: pull.versions })}</Tag>}
              {pull.state === "open" && changes_requested && <Tag tone="bad">{t("Changes requested")}</Tag>}
              {full && pull.state !== "closed" && <WishMark subject={`pull:${pull.id}`} />}
              {full && pull.auto && !isFinished(pull) && <Tag tone="active">{t("Merges when ready")}</Tag>}
            </span>
            {(repo || full) && <span className="pull-repo mono muted">{repo && <bdi>{repo_name}</bdi>}</span>}
            <span className="pull-by">
              {/* The run it came from is on its page. Here it would leave no room for the name. */}
              {full ? <By of={{ ...pull.author, run: null }} /> : <Who id={pull.author.member} />}
            </span>
            {!p.said && (full || !p.waiting) && <PullMark pull={pull} waits first={!full} />}
            {p.waiting && <span className="pull-size">{x.size && <Counts added={x.size.added} removed={x.size.removed} />}</span>}
            {(full || p.waiting) && (
              <span className="pull-age muted">
                <Time at={x.asked_at ?? pull.closed_at ?? pull.created_at} style="age" />
              </span>
            )}
            {!full && (
              <Peek>
                <MoreOf of={x} brief={briefs[i]} />
              </Peek>
            )}
          </li>
        );
      })}
    </Rows>
  );
}
