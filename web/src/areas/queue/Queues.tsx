import { Bot, CalendarClock, Pause, Play, Plus, Snowflake, Sun } from "lucide-react";
import { type ReactNode, useState } from "react";
import { Route, Routes, useNavigate, useParams } from "react-router";
import { useAll, useRead } from "../../api/client";
import type { Listed, QueueHalt, QueueRow, QueueTestShown } from "../../api/ops.gen";
import { fromServer, fullTime, list, plural, rich, t } from "../../text";
import { Act, By, CheckField, FormButton, Loaded, More, Notice, Page, Picker, Row, Rows, StatusMark, Tabs, TextField, Time, short } from "../../ui";
import { OneEntry } from "./Entry";
import { Measured } from "./Measured";
import { Settings } from "./Settings";
import { Checks, type QueueNow, EntryState, Expected, Missing, Place, lineAt, numbersOf, pullsNamed, titleOfEntry } from "./state";
import "./queue.css";

function All() {
  const read = useRead("queue.list", {});
  return (
    <Page title={t("Merge queues")}>
      <Loaded read={read}>
        {({ queues }) =>
          queues.length ? (
            <Rows label={t("Merge queues")}>
              {queues.map((q) => (
                <Row
                  key={`${q.repo}/${q.branch}`}
                  title={`${q.repo_name} / ${q.branch}`}
                  to={lineAt(q.repo, q.branch)}
                  meta={q.testing + q.waiting > 0 && t("{testing} in tests, {waiting} waiting", { testing: q.testing, waiting: q.waiting })}
                  status={
                    q.paused ? (
                      <StatusMark mark="paused" tone="wait">
                        {t("Paused")}
                      </StatusMark>
                    ) : q.frozen ? (
                      <StatusMark mark="paused" tone="wait">
                        {t("Frozen")}
                      </StatusMark>
                    ) : q.nobody_runs.length > 0 ? (
                      <StatusMark mark="failed" tone="bad">
                        {t("Nothing runs {checks}", { checks: list(q.nobody_runs) })}
                      </StatusMark>
                    ) : q.testing > 0 ? (
                      <StatusMark mark="half" tone="active">
                        {t("Testing")}
                      </StatusMark>
                    ) : (
                      <StatusMark mark="empty">{t("Nobody in line")}</StatusMark>
                    )
                  }
                />
              ))}
            </Rows>
          ) : (
            <Notice title={t("No branch has a merge queue yet")}>
              <p>{t("A merge queue tests each pull request together with everything ahead of it, and merges exactly what passed. Turn it on in a branch's rules, and the branch appears here.")}</p>
            </Notice>
          )
        }
      </Loaded>
    </Page>
  );
}

function AddPull(p: { queue: QueueNow }) {
  const go = useNavigate();
  const pulls = useAll("pulls.list", { repo: p.queue.repo }).data?.items ?? [];
  const free = pulls.filter((x: Listed) => x.pull.into === p.queue.branch && !p.queue.entries.some((e) => e.pulls.some((q) => q.id === x.pull.id)));
  return (
    <FormButton
      op="queue.add"
      primary
      icon={<Plus aria-hidden="true" />}
      input={(form) => {
        const pull = Number(form.get("pull"));
        return {
          pull,
          head: free.find((x) => x.pull.id === pull)?.pull.head ?? "",
          stack: form.has("stack"),
          bypass: String(form.get("bypass") ?? "").trim() || null,
        };
      }}
      onDone={(d) => void go(`/queue/entry/${d.entry.id}`)}
    >
      <Picker
        label={t("Pull request")}
        name="pull"
        required
        options={free.map((x) => ({ value: String(x.pull.id), name: `#${x.pull.id} ${x.pull.title}` }))}
      />
      <CheckField name="stack" label={t("With the ones it builds on")} hint={t("All of them are tested as one and land in one move, or none does.")} />
      <TextField name="bypass" label={t("Reason to merge without what is missing")} hint={t("Only for people whom the branch's rules name. It is tested all the same, and the reason is kept.")} maxLength={1000} />
    </FormButton>
  );
}

const reasonOf = (form: FormData): string => String(form.get("reason") ?? "");
/** The next morning, as the browser's own field for a moment wants it. */
const tomorrow = (): string => {
  const d = new Date(Date.now() + 86_400_000);
  const two = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}T09:00`;
};
function Control(p: { queue: QueueNow }) {
  const { repo, branch, paused, frozen, access } = p.queue;
  const which = { repo, branch };
  return (
    <>
      {access === "manage" &&
        (frozen ? (
          <Act op="queue.thaw" input={which} icon={Sun} />
        ) : (
          <FormButton
            op="queue.freeze"
            icon={<Snowflake aria-hidden="true" />}
            input={(form) => ({ ...which, until: new Date(String(form.get("until"))).getTime(), reason: reasonOf(form) })}
          >
            <p>{t("Testing goes on, and nothing merges. Whatever has passed merges when the freeze ends.")}</p>
            <TextField name="until" type="datetime-local" label={t("Until")} hint={t("In your own time zone.")} defaultValue={tomorrow()} required />
            <TextField name="reason" label={t("Reason")} hint={t("Everyone with something in line sees it.")} maxLength={1000} required />
          </FormButton>
        ))}
      {access === "manage" &&
        (paused ? (
          <Act op="queue.resume" input={which} icon={Play} />
        ) : (
          <FormButton op="queue.pause" icon={<Pause aria-hidden="true" />} input={(form) => ({ ...which, until: form.get("until") ? new Date(String(form.get("until"))).getTime() : null, reason: reasonOf(form) })}>
            <p>{t("Nothing new is tested or merged until the pause ends. Everyone keeps their place.")}</p>
            <TextField name="reason" label={t("Reason")} hint={t("Everyone with something in line sees it.")} maxLength={1000} required autoFocus />
            <TextField name="until" type="datetime-local" label={t("Until")} hint={t("In your own time zone. Leave it empty to pause until someone resumes the queue.")} />
          </FormButton>
        ))}
      {(access === "manage" || access === "write") && <AddPull queue={p.queue} />}
    </>
  );
}

/** An agent's pause or freeze, made longer by a person, who then stands behind it. */
function Extend(p: { queue: QueueNow; op: "queue.pause" | "queue.freeze" }) {
  const { repo, branch } = p.queue;
  const name = p.op === "queue.pause" ? t("Extend pause") : t("Extend freeze");
  return (
    <FormButton
      op={p.op}
      label={name}
      submit={name}
      icon={<CalendarClock aria-hidden="true" />}
      input={(form) => ({ repo, branch, until: new Date(String(form.get("until"))).getTime(), reason: reasonOf(form) })}
    >
      <p>{t("An agent set this. From now on it is yours, and your reason is shown.")}</p>
      <TextField name="until" type="datetime-local" label={t("Until")} hint={t("In your own time zone.")} defaultValue={tomorrow()} required />
      <TextField name="reason" label={t("Reason")} hint={t("Everyone with something in line sees it.")} maxLength={1000} required />
    </FormButton>
  );
}
/** After an agent stopped the queue, the others wait a day, unless a person says otherwise. */
function AgentsWait(p: { queue: QueueNow; from: number }) {
  const { repo, branch, access } = p.queue;
  return (
    <div className="queue-agents-wait">
      <p className="muted small">{t("An agent stopped this queue lately. No agent can do so again until {time}.", { time: fullTime(p.from) })}</p>
      {access === "manage" && <Act op="queue.let_agents_pause" input={{ repo, branch }} icon={Bot} />}
    </div>
  );
}

function Halted(p: { halt: QueueHalt; title: string; extend?: ReactNode }) {
  return (
    <div className="notice boxed" role="status">
      <strong>{p.title}</strong>
      <p dir="auto">{p.halt.reason}</p>
      <p className="small">
        <By of={p.halt.by} /> <Time at={p.halt.at} />
        {p.halt.until && <> · {t("Until {time}", { time: fullTime(p.halt.until) })}</>}
      </p>
      <p className="small">
        {p.halt.by_agent
          ? t("Whoever manages the repository can end it. Only a person can make it longer.")
          : t("Whoever manages the repository can end it.")}
      </p>
      {p.halt.by_agent && p.extend}
    </div>
  );
}

function InLine(p: { row: QueueRow }) {
  const { row } = p;
  return (
    <Row
      title={titleOfEntry(row)}
      to={`/queue/entry/${row.entry.id}`}
      lead={<span className="queue-place">{row.place}</span>}
      status={<EntryState row={row} />}
      meta={
        <span className="queue-meta">
          <span className="mono">{numbersOf(row)}</span>
          <Place row={row} />
          <span dir="auto">{fromServer(row.why)}</span>
        </span>
      }
      actions={<Expected at={row.expected} />}
    />
  );
}

/** What a group is tested as: exactly what the branch would then be. */
function Group(p: { test: QueueTestShown; branch: string }) {
  const { test, verdict } = p.test;
  const n = test.entries.length;
  return (
    <li className="queue-knot" data-verdict={verdict}>
      <header>
        <h2>
          {verdict === "passed"
            ? plural(n, { one: "Passed", other: "Passed together" })
            : verdict === "failed"
              ? plural(n, { one: "Failed", other: "Failed together" })
              : verdict === "untested"
                ? t("Tested next")
                : plural(n, { one: "Being tested", other: "Being tested together" })}
        </h2>
        <span className="muted small">
          {test.ahead.length > 0
            ? rich("On top of {branch} and {pulls}, as {commit}", {
                branch: <bdi key="b">{p.branch}</bdi>,
                pulls: pullsNamed(test.ahead),
                commit: <span key="c" className="mono">{short(test.commit)}</span>,
              })
            : rich("On top of {branch}, as {commit}", { branch: <bdi key="b">{p.branch}</bdi>, commit: <span key="c" className="mono">{short(test.commit)}</span> })}
        </span>
      </header>
      <Checks test={p.test} />
    </li>
  );
}

function Line(p: { queue: QueueNow }) {
  const { entries, tests, branch, checks, recent } = p.queue;
  const inTests = new Set(tests.flatMap((x) => x.test.entries));
  const waiting = entries.filter((e) => !inTests.has(e.entry.id));
  // The same check is missing for everyone behind, so it is said once, for the first.
  const first = tests.find((x) => x.checks.some((c) => c.missing));
  if (entries.length === 0)
    return (
      <>
        <Notice title={t("Nobody is in line")}>
          <p>{t("Add a pull request, and it is tested on top of {branch} exactly as it will land.", { branch })}</p>
        </Notice>
        <Recent rows={recent} />
      </>
    );
  return (
    <>
      {first && first.checks.filter((c) => c.missing).map((c) => <Missing key={c.name} check={c} test={first} />)}
      <div>
        <Rows label={t("In line for {branch}", { branch })} className="queue-line">
          <li className="queue-knot">
            <h2>
              <bdi>{branch}</bdi>
            </h2>
            <span className="muted small">
              {checks.length ? rich("Only what passed {checks} lands here, in this order.", { checks: <bdi key="c" className="mono">{list(checks)}</bdi> }) : t("Whatever is below lands here, in this order.")}
            </span>
          </li>
          {tests.flatMap((x) => [
            <Group key={x.test.id} test={x} branch={branch} />,
            ...entries.filter((e) => x.test.entries.includes(e.entry.id)).map((e) => <InLine key={e.entry.id} row={e} />),
          ])}
          {waiting.length > 0 && (
            <li className="queue-knot">
              <h2>{t("Waiting for a test")}</h2>
            </li>
          )}
          {waiting.map((e) => (
            <InLine key={e.entry.id} row={e} />
          ))}
        </Rows>
      </div>
      <Recent rows={recent} />
    </>
  );
}

const Ended = (p: { rows: QueueRow[]; label: string }) => (
  <Rows label={p.label}>
    {p.rows.map((row) => (
      <Row
        key={row.entry.id}
        title={titleOfEntry(row)}
        to={`/queue/entry/${row.entry.id}`}
        meta={
          <span className="queue-meta">
            <span className="mono">{numbersOf(row)}</span>
            {row.entry.state === "removed" && <span dir="auto">{fromServer(row.why)}</span>}
            {row.entry.ended && <Time at={row.entry.ended} />}
          </span>
        }
        status={<EntryState row={row} />}
      />
    ))}
  </Rows>
);
function Recent(p: { rows: QueueRow[] }) {
  if (p.rows.length === 0) return null;
  return (
    <section>
      <header>
        <h2>{t("Just now")}</h2>
      </header>
      <Ended rows={p.rows.slice(0, 5)} label={t("Just now")} />
    </section>
  );
}

function PastPage(p: { queue: QueueNow; after: string | null; last: boolean; onMore: (next: string) => void }) {
  const read = useRead("queue.history", { repo: p.queue.repo, branch: p.queue.branch, after: p.after });
  return (
    <Loaded read={read}>
      {(page) => (
        <>
          {page.items.length ? (
            <Ended rows={page.items} label={t("History")} />
          ) : (
            <Notice title={t("Nothing has merged here yet")}>
              <p>{t("What merges through the queue, and what leaves it and why, is kept here.")}</p>
            </Notice>
          )}
          {p.last && <More next={page.next} busy={read.isFetching} onMore={() => page.next && p.onMore(page.next)} />}
        </>
      )}
    </Loaded>
  );
}
function Past(p: { queue: QueueNow }) {
  const [pages, setPages] = useState<(string | null)[]>([null]);
  return pages.map((after, i) => (
    <PastPage key={after ?? ""} queue={p.queue} after={after} last={i === pages.length - 1} onMore={(next) => setPages([...pages, next])} />
  ));
}

function Branch() {
  const { repo = "", view = "line", "*": branch = "" } = useParams();
  const read = useRead("queue.get", { repo, branch });
  const views: [string, string][] = [
    ["line", t("In line")],
    ["history", t("History")],
    ["measures", t("Measures")],
    ["settings", t("Settings")],
  ];
  const inside = (queue: QueueNow): ReactNode => {
    switch (view) {
      case "history":
        return <Past queue={queue} />;
      case "measures":
        return <Measured queue={queue} />;
      case "settings":
        return <Settings queue={queue} />;
      default:
        return <Line queue={queue} />;
    }
  };
  return (
    <Loaded read={read}>
      {(queue) => (
        <Page
          title={`${queue.repo_name} / ${queue.branch}`}
          crumbs={[{ name: t("Merge queues"), to: "/queue" }]}
          actions={<Control queue={queue} />}
          tabs={
            <Tabs
              label={t("About this queue")}
              at={lineAt(repo, branch, view)}
              tabs={views.map(([path, name]) => ({ to: lineAt(repo, branch, path), name, ...(path === "line" ? { count: queue.entries.length } : {}) }))}
            />
          }
        >
          {queue.paused && <Halted halt={queue.paused} title={t("This queue is paused")} extend={queue.access === "manage" && <Extend queue={queue} op="queue.pause" />} />}
          {queue.frozen && <Halted halt={queue.frozen} title={t("Merging is frozen")} extend={queue.access === "manage" && <Extend queue={queue} op="queue.freeze" />} />}
          {queue.agents_from != null && !queue.paused && !queue.frozen && <AgentsWait queue={queue} from={queue.agents_from} />}
          {!queue.required && (
            <Notice title={t("The branch's rules do not ask for this queue")}>
              <p>{t("What is in line still goes through it. Pull requests can also merge without it.")}</p>
            </Notice>
          )}
          {inside(queue)}
        </Page>
      )}
    </Loaded>
  );
}

export function Queues() {
  return (
    <Routes>
      <Route path="entry/:id" element={<OneEntry />} />
      <Route path=":repo/:view/*" element={<Branch />} />
      <Route path="*" element={<All />} />
    </Routes>
  );
}
