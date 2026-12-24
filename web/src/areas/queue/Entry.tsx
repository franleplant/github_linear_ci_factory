import { ArrowUpDown, LogOut, RotateCcw, Unlink } from "lucide-react";
import { type ReactNode, useState } from "react";
import { Link, useParams } from "react-router";
import { useRead } from "../../api/client";
import type { Ops, QueueNote, QueuePriority, QueueRow, QueueTestShown } from "../../api/ops.gen";
import { fromServer, plural, rich, t } from "../../text";
import { Act, Anchored, By, Commit, Facts, FormButton, Loaded, ObjectPage, Reference, Section, SelectField, Side, StatusMark, TextField, Time, short } from "../../ui";
import { Checks, EntryState, Expected, Place, VerdictMark, causes, lineAt, money, priorities, pullsNamed, titleOfEntry } from "./state";
import "./queue.css";

type Detail = Ops["queue.entry"]["output"];

/** What another priority would do, before anyone does it (MQ-6). */
function Priority(p: { row: QueueRow }) {
  const { entry } = p.row;
  const now = entry.urgent ? "urgent" : entry.priority;
  const [to, setTo] = useState<string>(now === "normal" ? "high" : "normal");
  const read = useRead("queue.preview", { entry: entry.id, ...wanted(to) });
  const options = [
    { value: "urgent", name: t("Urgent fix: ahead of everything, whatever the limits") },
    ...(["high", "normal", "low"] as const).map((x) => ({ value: x, name: priorities[x] })),
  ];
  return (
    <>
      {/* The list is a part of the form, and what it is on now decides what is shown below it. */}
      <div onChange={(e) => e.target instanceof HTMLSelectElement && setTo(e.target.value)}>
        <SelectField name="to" label={t("Priority")} options={options.filter((o) => o.value !== now)} defaultValue={to} />
      </div>
      <p role="status">
        {read.data &&
          (read.data.place === read.data.to
            ? t("It stays at place {n}, because it passes only those with a lower priority, and each only so many times.", { n: read.data.place })
            : `${t("It goes from place {from} to {to}.", { from: read.data.place, to: read.data.to })} ${plural(read.data.retested, { one: "{n} entry has to be tested again.", other: "{n} entries have to be tested again." })}`)}
      </p>
      <TextField name="reason" label={t("Reason")} hint={t("It is kept in the history of this entry.")} maxLength={1000} required />
    </>
  );
}
const wanted = (to: string): { priority?: QueuePriority; urgent: boolean } => (to === "urgent" ? { urgent: true } : { priority: to as QueuePriority, urgent: false });

/** Puts it in line again, at the commit its pull request is at now. */
function Again(p: { row: Detail }) {
  const top = p.row.pulls[p.row.pulls.length - 1];
  const pull = useRead("pulls.get", { pull: top?.id ?? 0 }, top !== undefined).data?.pull;
  if (!pull || pull.state !== "open") return null;
  if (p.row.too_often && pull.head === top?.head)
    return (
      <FormButton op="queue.allow_try" icon={<RotateCcw aria-hidden="true" />} input={(form) => ({ pull: pull.id, reason: String(form.get("reason")) })}>
        <p>{t("It can then be queued once more with the same contents. If that fails too, it has to change.")}</p>
        <TextField name="reason" label={t("Reason")} hint={t("Such as a failure of the machines that run checks. It is kept on record.")} maxLength={1000} required />
      </FormButton>
    );
  const lost = p.row.lost;
  if (lost.length > 0 && pull.head === top?.head)
    return (
      <FormButton op="queue.let_cases_go" icon={<Unlink aria-hidden="true" />} input={(form) => ({ pull: pull.id, reason: String(form.get("reason")) })}>
        <p>{t("These tests failed before, and the last run did not try them again. Accept this only if they are gone on purpose. It can then be queued without them.")}</p>
        <ul>
          {lost.map((name) => (
            <li key={name}>
              <bdi className="mono">{name}</bdi>
            </li>
          ))}
        </ul>
        <TextField name="reason" label={t("Reason")} hint={t("Such as what replaced them. It is kept on record.")} maxLength={1000} required />
      </FormButton>
    );
  if (!pull) return null;
  return <Act op="queue.add" input={{ pull: pull.id, head: pull.head, stack: p.row.pulls.length > 1 }} label={t("Queue again")} icon={RotateCcw} primary={pull.head !== top?.head} />;
}

function Actions(p: { row: Detail }) {
  const { entry } = p.row;
  if (entry.state === "merged") return null;
  if (entry.state === "removed") return <Again row={p.row} />;
  return (
    <>
      <FormButton op="queue.prioritize" icon={<ArrowUpDown aria-hidden="true" />} input={(form) => ({ entry: entry.id, ...wanted(String(form.get("to"))), reason: String(form.get("reason")) })}>
        <Priority row={p.row} />
      </FormButton>
      <FormButton op="queue.remove" icon={<LogOut aria-hidden="true" />} input={(form) => ({ entry: entry.id, reason: String(form.get("reason") ?? "").trim() || null })}>
        <p>{entry.private ? t("What is private stays so and leaves its own queue too. Those who work on it can queue it again.") : t("What is behind it is tested again without it. The pull request stays open and can be queued again.")}</p>
        <TextField name="reason" label={t("Reason")} hint={entry.private ? t("Everyone who can read this repository can read it here.") : t("Shown to its author.")} maxLength={1000} />
      </FormButton>
    </>
  );
}

/** Another pull request, by its own entry in the queue. */
function Beside(p: { pull: number }) {
  const entry = useRead("queue.entry", { pull: p.pull }).data?.entry;
  return entry ? <Reference subject={`queue_entry:${entry.id}`} /> : <span>{pullsNamed([p.pull])}</span>;
}

function Why(p: { row: Detail }) {
  const { entry, why, place } = p.row;
  const removal = entry.removal;
  const title = removal ? t("Why it left") : entry.state === "merged" ? t("Where it is") : t("Why it is where it is");
  return (
    <Section title={title}>
      <p className="queue-why" dir="auto">
        {fromServer(why)}
      </p>
      {!removal && place && entry.state !== "merged" && <Expected at={p.row.expected} />}
      {p.row.too_often && <p dir="auto">{fromServer(p.row.too_often)}</p>}
      {removal?.asking && (
        <StatusMark mark="half" tone="active">
          {t("Finding out what it does not go together with")}
        </StatusMark>
      )}
      {removal && removal.about.length + removal.with.length > 0 && (
        <Facts
          facts={[
            ...(removal.about.length
              ? [[removal.cause === "conflict" ? t("Files") : removal.cause === "untried" ? t("Left out") : t("Failed"), <bdi key="a" className="mono">{removal.about.join(", ")}</bdi>] as [string, ReactNode]]
              : []),
            ...(removal.with.length
              ? [[t("Not with"), <span key="w" className="facts">{removal.with.map((id) => <Beside key={id} pull={id} />)}</span>] as [string, ReactNode]]
              : []),
          ]}
        />
      )}
    </Section>
  );
}

function Tested(p: { test: QueueTestShown; branch: string }) {
  const { test, verdict } = p.test;
  const with_ = test.entries.length;
  const trouble = test.trouble;
  const names = {
    branch: <bdi key="b">{p.branch}</bdi>,
    pulls: pullsNamed(test.ahead),
    commit: (
      <span key="c" className="mono">
        {short(test.commit)}
      </span>
    ),
  };
  return (
    <Anchored subject={`queue_entry:${test.entries[test.entries.length - 1]}`} part={`test-${test.id}`} label={t("this test")}>
      <header>
        <VerdictMark verdict={verdict} />
        <strong>{test.asks ? t("To find the cause") : with_ > 1 ? plural(with_, { one: "By itself", other: "Together with others, {n} in all" }) : t("By itself")}</strong>
        <span className="muted small">
          <Time at={test.at} />
        </span>
      </header>
      <p className="muted small">
        {test.asks
          ? rich("Without what may be responsible, on {branch} as it was at {onto}. Tested as {commit}.", {
              ...names,
              onto: (
                <span key="o" className="mono">
                  {short(test.onto)}
                </span>
              ),
            })
          : test.ahead.length ? rich("On top of {branch} and {pulls}. Tested as {commit}.", names) : rich("On top of {branch}. Tested as {commit}.", names)}
      </p>
      {trouble && (
        <p>
          {trouble === "timed_out"
            ? t("It took too long.")
            : trouble === "nothing_left"
              ? t("It changes nothing any more.")
              : trouble === "commits"
                ? t("Its commits cannot be put on the branch one by one.")
                : "conflict" in trouble
                  ? t("These files conflict: {files}", { files: trouble.conflict.files.join(", ") })
                  : fromServer("evidence" in trouble ? trouble.evidence.why : trouble.refused.why)}
        </p>
      )}
      {(test.redefined ?? []).length > 0 && <p>{t("The change to these workflows was accepted, so they run as this version has them: {files}", { files: (test.redefined ?? []).join(", ") })}</p>}
      {test.proving && <p>{t("Evidence that the branch asks for is being made again on this version. What people read and what was recorded counts from before.")}</p>}
      <Checks test={p.test} tries />
    </Anchored>
  );
}

function told(repo: string, note: QueueNote, tests: QueueTestShown[]): ReactNode {
  const { what } = note;
  if (what === "added") return t("Queued");
  if (what === "removed") return t("Left the queue");
  if ("testing" in what) {
    const ahead = tests.find((x) => x.test.id === what.testing.test)?.test.ahead ?? [];
    return ahead.length ? t("Its test began, on top of {pulls}", { pulls: pullsNamed(ahead) }) : t("Its test began");
  }
  if ("passed" in what) return t("Everything passed");
  if ("sent_back" in what) return <span dir="auto">{fromServer(what.sent_back.why)}</span>;
  if ("retried" in what) return rich("{check} failed and is tried again", { check: <bdi key="c" className="mono">{what.retried.check}</bdi> });
  if ("moved" in what) {
    const { by, priority, reason, urgent } = what.moved;
    const values = { who: <By key="w" of={by} />, priority: priorities[priority], reason: <bdi key="r">{reason}</bdi> };
    return urgent ? rich("{who} made it an urgent fix: {reason}", values) : rich("{who} changed its priority to {priority}: {reason}", values);
  }
  if ("overtaken" in what) return rich("{entry} went ahead of it", { entry: <Reference key="e" subject={`queue_entry:${what.overtaken.by}`} /> });
  return rich("Merged as {commit}", { commit: <Commit key="c" repo={repo} id={what.merged.commit} /> });
}

function Shown(p: { detail: Detail }) {
  const { entry, tests, pulls, failed_before, limit } = p.detail;
  const queue = useRead("queue.get", { repo: entry.repo, branch: entry.branch }).data;
  const cost = tests.reduce((n, x) => n + x.test.cost, 0);
  const { delays } = entry;
  const held: string[] = [
    ...(entry.overtaken ? [plural(entry.overtaken, { one: "Overtaken once", other: "Overtaken {n} times" })] : []),
    ...(delays.urgent ? [plural(delays.urgent, { one: "One urgent fix", other: "{n} urgent fixes" })] : []),
    ...(delays.pauses ? [plural(delays.pauses, { one: "One pause", other: "{n} pauses" })] : []),
    ...(delays.freezes ? [plural(delays.freezes, { one: "One freeze", other: "{n} freezes" })] : []),
  ];
  return (
    <ObjectPage
      subject={`queue_entry:${entry.id}`}
      title={titleOfEntry(p.detail)}
      crumbs={[
        { name: t("Merge queues"), to: "/queue" },
        { name: queue ? `${queue.repo_name} / ${entry.branch}` : entry.branch, to: lineAt(entry.repo, entry.branch) },
      ]}
      status={<EntryState row={p.detail} />}
      facts={
        <>
          {p.detail.place && <span>{t("Place {n}", { n: p.detail.place })}</span>}
          <Place row={p.detail} />
        </>
      }
      actions={<Actions row={p.detail} />}
      side={
        <Side title={t("Details")}>
          <Facts
            facts={[
              ...(entry.private ? [] : [[t("Queued by"), <By key="w" of={entry.by} />] as [string, ReactNode]]),
              [t("Queued"), entry.automatic ? <span key="q"><Time at={entry.at} /> {t("by itself, once it was ready")}</span> : <Time key="q" at={entry.at} />],
              [t("Priority"), entry.urgent ? t("Urgent fix") : priorities[entry.priority]],
              ...(held.length ? [[t("Held up by"), <span key="h">{held.map((x) => <div key={x}>{x}</div>)}</span>] as [string, ReactNode]] : []),
              ...(entry.private ? [] : [[t("Tested"), plural(entry.tests, { one: "Once", other: "{n} times" })] as [string, ReactNode]]),
              ...(failed_before > 0
                ? [[t("Failed before"), limit ? t("{n} of {limit} times with the same contents", { n: failed_before, limit }) : plural(failed_before, { one: "Once with the same contents", other: "{n} times with the same contents" })] as [string, ReactNode]]
                : []),
              ...(cost > 0 ? [[t("Cost"), money(cost)] as [string, ReactNode]] : []),
              ...(entry.commit ? [[t("Merged as"), <Commit key="c" repo={entry.repo} id={entry.commit} />] as [string, ReactNode]] : []),
              ...(entry.removal ? [[t("Cause"), causes[entry.removal.cause]] as [string, ReactNode]] : []),
              ...(entry.removal?.by ? [[t("Taken out by"), <By key="b" of={entry.removal.by} />] as [string, ReactNode]] : []),
            ]}
          />
        </Side>
      }
    >
      <Why row={p.detail} />
      {pulls.length > 0 && (
        <Section title={plural(pulls.length, { one: "What it merges", other: "What it merges, in this order" })}>
          <ol className="queue-what">
            {pulls.map((x) => (
              <li key={x.id}>
                <span className="queue-number mono">#{x.id}</span>
                <span dir="auto">{x.title}</span>
                <span className="queue-meta small">
                  <By of={x.author} />
                  <Commit repo={entry.repo} id={x.head} />
                  <Link to={`/pulls/${x.id}`} aria-label={t("Evidence for #{n}", { n: x.id })}>
                    {t("Evidence")}
                  </Link>
                </span>
              </li>
            ))}
          </ol>
          {entry.bypass && (
            <p>
              {rich("{who} merges it without what is missing: {reason}", {
                who: <By key="w" of={entry.bypass.by} />,
                reason: (
                  <span key="r" dir="auto">
                    {entry.bypass.reason}
                  </span>
                ),
              })}
            </p>
          )}
        </Section>
      )}
      <Section title={t("Tests")}>
        {tests.length === 0 ? (
          <p className="muted">{t("It has not been tested yet.")}</p>
        ) : (
          <div className="queue-tests">
            {[...tests].reverse().map((x) => (
              <Tested key={x.test.id} test={x} branch={entry.branch} />
            ))}
          </div>
        )}
      </Section>
      <Section title={t("History")}>
        <ol className="queue-story">
          {entry.history.map((n, i) => (
            <li key={`${n.at} ${i}`}>
              <Time at={n.at} style="clock" />
              <span>{told(entry.repo, n, tests)}</span>
            </li>
          ))}
        </ol>
      </Section>
    </ObjectPage>
  );
}

export function OneEntry() {
  const { id = "" } = useParams();
  const read = useRead("queue.entry", { entry: id });
  return <Loaded read={read}>{(detail) => <Shown detail={detail} />}</Loaded>;
}
