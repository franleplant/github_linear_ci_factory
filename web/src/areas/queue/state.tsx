// How entries, tests and checks look wherever they appear.
import type { Ops, QueueCheckShown, QueueEntryState, QueuePriority, QueueRemovalCause, QueueRow, QueueTestShown, QueueVerdict } from "../../api/ops.gen";
import { Link } from "react-router";
import { fullTime, list, number, plural, rich, t } from "../../text";
import { type Mark, Reference, StatusMark, Tag, Time, type Tone, useNow } from "../../ui";

export type QueueNow = Ops["queue.get"]["output"];

export const lineAt = (repo: string, branch: string, view = "line"): string => `/queue/${repo}/${view}/${branch.split("/").map(encodeURIComponent).join("/")}`;
/** `queue:zbw…/feature/x` names a repository and a branch, which can have slashes of its own. */
export const queueOf = (id: string): { repo: string; branch: string } => {
  const at = id.indexOf("/");
  return { repo: id.slice(0, at), branch: id.slice(at + 1) };
};

export const titleOfEntry = (row: Pick<QueueRow, "pulls" | "entry">): string => (row.entry.private ? t("Private entry") : (row.pulls[row.pulls.length - 1]?.title ?? t("Pull request")));
export const numbersOf = (row: Pick<QueueRow, "pulls">): string => row.pulls.map((p) => `#${number(p.id, { useGrouping: false })}`).join(" ");
export const pullsNamed = (ids: number[]): string =>
  ids.length === 1
    ? t("pull request {n}", { n: String(ids[0]) })
    : t("pull requests {list}", { list: list(ids.map(String)) });
export const money = (millionths: number): string => number(millionths / 1_000_000, { style: "currency", currency: "USD" });

const states: Record<QueueEntryState, { mark: Mark; name: string; tone?: Tone }> = {
  waiting: { mark: "empty", name: t("Waiting") },
  testing: { mark: "half", name: t("Testing"), tone: "active" },
  passed: { mark: "done", name: t("Passed"), tone: "good" },
  merged: { mark: "done", name: t("Merged"), tone: "good" },
  removed: { mark: "crossed", name: t("Removed") },
};
export const causes: Record<QueueRemovalCause, string> = {
  check_failed: t("A check failed"),
  untried: t("A test that failed before was not tried again"),
  timed_out: t("Its test took too long"),
  conflict: t("It conflicts with what is ahead"),
  nothing_left: t("Nothing was left to merge"),
  policy: t("The branch's rules no longer allow it"),
  changed: t("The pull request changed"),
  branch_gone: t("The branch is gone"),
  by_hand: t("Someone took it out"),
};
const isFailure = (c?: QueueRemovalCause): boolean => c === "check_failed" || c === "untried" || c === "timed_out" || c === "conflict";

export function EntryState(p: { row: Pick<QueueRow, "entry"> }) {
  const { state, removal } = p.row.entry;
  const bad = state === "removed" && isFailure(removal?.cause);
  const { mark, name, tone } = states[state];
  return (
    <StatusMark mark={bad ? "failed" : mark} {...(bad ? { tone: "bad" as const } : tone ? { tone } : {})}>
      {name}
    </StatusMark>
  );
}

const verdicts: Record<QueueVerdict, { mark: Mark; name: string; tone?: Tone }> = {
  untested: { mark: "empty", name: t("Not started") },
  testing: { mark: "half", name: t("Testing"), tone: "active" },
  passed: { mark: "done", name: t("Passed"), tone: "good" },
  failed: { mark: "failed", name: t("Failed"), tone: "bad" },
};
export function VerdictMark(p: { verdict: QueueVerdict }) {
  const { mark, name, tone } = verdicts[p.verdict];
  return (
    <StatusMark mark={mark} {...(tone ? { tone } : {})}>
      {name}
    </StatusMark>
  );
}

/** Nobody will say how this check went. Someone has to change a workflow or the rule. */
export function Missing(p: { check: QueueCheckShown; test: QueueTestShown }) {
  const { name, missing } = p.check;
  const { repo, until } = p.test.test;
  const check = <bdi key="c" className="mono">{name}</bdi>;
  return (
    <div className="notice boxed" role="status">
      <p>
        {missing === "off"
          ? rich("Nothing runs {check}. The workflow that has it is not turned on.", { check })
          : missing === "not_for_queue"
            ? rich("Nothing runs {check} here. The workflow that has it does not start on queue.testing, so not for the queue.", { check })
            : rich("Nothing runs {check}. No workflow here has a step with this check.", { check })}{" "}
        {t("What waits for it leaves the queue {time}. Queue it again once this is settled.", { time: fullTime(until) })}
      </p>
      <span className="actions">
        <Link className="button" to={`/workflows/all?in=${encodeURIComponent(`repo:${repo}`)}`}>
          {t("Workflows")}
        </Link>
        <Link className="button" to={`/code/${repo}/rules`}>
          {t("The branch's rules")}
        </Link>
      </span>
    </div>
  );
}

const stuck = { mark: "dashed" as Mark, tone: "wait" as Tone, name: t("Nothing runs it") };
function OneCheck(p: { check: QueueCheckShown; test: QueueTestShown; tries?: boolean }) {
  const { name, verdict, unreliable, failed_before } = p.check;
  const full = p.test.test.checks.find((c) => c.name === name);
  const { mark, tone, name: word } = p.check.missing ? stuck : verdicts[verdict];
  const tries = full?.tries ?? [];
  return (
    <li>
      <StatusMark mark={mark} {...(tone ? { tone } : {})}>
        <bdi className="mono">{name}</bdi> <span className="unseen">{word}</span>
      </StatusMark>
      {p.check.missing && <Tag tone="wait">{t("Nothing runs it")}</Tag>}
      {p.tries && p.check.missing && <Missing check={p.check} test={p.test} />}
      {unreliable && <Tag tone="wait">{t("Unreliable: failed, then passed")}</Tag>}
      {!unreliable && verdict === "testing" && tries.some((x) => !x.passed) && <Tag tone="wait">{t("Failed, being tried again")}</Tag>}
      {p.tries && verdict === "testing" && full?.awaits && <Tag tone="wait">{t("Passed, and a test that failed before is still being tried")}</Tag>}
      {failed_before > 0 && <Tag>{plural(failed_before, { one: "Failed once before on the same contents", other: "Failed {n} times before on the same contents" })}</Tag>}
      {p.tries && full?.before && (
        <span className="queue-tries">
          {t("It passed before on exactly these contents, in")} <Reference subject={`run:${full.before}`} />
        </span>
      )}
      {p.tries && tries.length > 0 && (
        <ol className="queue-tries">
          {tries.map((x, i) => (
            <li key={`${x.run} ${x.at}`}>
              {x.silent ? t("Try {n} ended without a result", { n: i + 1 }) : x.passed ? t("Try {n} passed", { n: i + 1 }) : x.untried?.length ? t("Try {n} passed, but left tests out", { n: i + 1 }) : x.failing?.length ? t("Try {n} passed, but a test that failed before failed again", { n: i + 1 }) : t("Try {n} failed", { n: i + 1 })} <Time at={x.at} />{" "}
              <Reference subject={`run:${x.run}`} />
              {x.untried?.length || x.failing?.length ? (
                <ul className="queue-untried" aria-label={x.untried?.length ? t("Not tried again") : t("Failed again")}>
                  {[...(x.untried ?? []), ...(x.failing ?? [])].map((name) => (
                    <li key={name}>
                      <bdi className="mono">{name}</bdi>
                    </li>
                  ))}
                </ul>
              ) : null}
            </li>
          ))}
        </ol>
      )}
    </li>
  );
}
/** Each check of a test. `tries` also shows every time it ran. */
export function Checks(p: { test: QueueTestShown; tries?: boolean }) {
  if (p.test.checks.length === 0) return <p className="muted small">{t("The branch's rules ask for no checks.")}</p>;
  return (
    <ul className="queue-checks" data-tries={p.tries} aria-label={t("Checks")}>
      {p.test.checks.map((c) => (
        <OneCheck key={c.name} check={c} test={p.test} {...(p.tries ? { tries: true } : {})} />
      ))}
    </ul>
  );
}

export const priorities: Record<QueuePriority, string> = { low: t("Low"), normal: t("Normal"), high: t("High") };
/** Only what is not as usual. */
export function Place(p: { row: QueueRow }) {
  const { urgent, priority, overtaken, delays, bypass, pulls } = p.row.entry;
  return (
    <>
      {urgent ? <Tag tone="bad">{t("Urgent fix")}</Tag> : priority !== "normal" && <Tag>{priority === "high" ? t("High priority") : t("Low priority")}</Tag>}
      {pulls.length > 1 && <Tag>{plural(pulls.length, { one: "{n} pull request", other: "Stack of {n}" })}</Tag>}
      {bypass && <Tag tone="wait">{t("Merges without what is missing")}</Tag>}
      {overtaken > 0 && <Tag>{plural(overtaken, { one: "Overtaken once", other: "Overtaken {n} times" })}</Tag>}
      {delays.urgent > 0 && <Tag>{plural(delays.urgent, { one: "Held up by an urgent fix", other: "Held up by {n} urgent fixes" })}</Tag>}
      {delays.pauses > 0 && <Tag>{plural(delays.pauses, { one: "Held up by a pause", other: "Held up by {n} pauses" })}</Tag>}
      {delays.freezes > 0 && <Tag>{plural(delays.freezes, { one: "Held up by a freeze", other: "Held up by {n} freezes" })}</Tag>}
    </>
  );
}

/** When it should merge, as far as anybody can tell. */
export function Expected(p: { at: number | null | undefined }) {
  const now = useNow();
  if (!p.at) return null;
  return (
    <span className="muted small tabular queue-expected">
      {p.at <= now + 30_000 ? t("Merges any moment") : <>{t("Merges")} <Time at={p.at} /></>}
    </span>
  );
}
