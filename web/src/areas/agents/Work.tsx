// An agent at work: its plan, what it is doing, what it cost, its record, and how to steer it
// (FAC-6, FAC-7, FAC-11, FAC-13). `AgentStep` is also part of the page of a run.
import { Link, useLocation, useNavigate } from "react-router";
import { ArrowRight, Wrench } from "lucide-react";
import { Suspense, useRef, useState } from "react";
import { titleOf, useRead } from "../../api/client";
import { type AgentWork, type OpName, type StepRun, type ToolResult, type TranscriptEntry, ops } from "../../api/ops.gen";
import { duration, fromServer, number, plural, rich, t } from "../../text";
import { Act, By, Copyable, Facts, Form, FormButton, Loaded, NamesLead, OutcomeOf, Reference, Rows, RunMark, Said, SelectField, StatusMark, Tag, TextField, Time, Who, useAreas, useNow, usePrefs } from "../../ui";
import { useSettled } from "../../ui/settled";
import { CorrectionsOfRun } from "./Corrections";
import { FlagRow } from "./Flags";
import { StepMark, dollars } from "./parts";

type Which = { run: string; at: number; item: number };

/** The plan as points on a line. The one it is at is marked. */
function Milestones(p: { work: AgentWork; working: boolean }) {
  const at = p.work.plan.findIndex((m) => !m.done);
  if (p.work.program) return <p className="muted">{t("Its plan is not available. It works with the program {name}, which does not say it.", { name: p.work.program.name })}</p>;
  if (p.work.plan.length === 0) return p.working ? <p className="muted">{t("It has not said yet what it is going to do.")}</p> : null;
  return (
    <ol className="agents-milestones" aria-label={t("Its plan")}>
      {p.work.plan.map((m, i) => (
        <li key={i} aria-current={p.working && i === at ? "step" : undefined}>
          {m.done ? (
            <StatusMark mark="done" tone="good">
              <span dir="auto">{m.text}</span>
            </StatusMark>
          ) : (
            <StatusMark mark={p.working && i === at ? "half" : "empty"} {...(p.working && i === at ? { tone: "active" as const } : {})}>
              <span dir="auto">{m.text}</span>
            </StatusMark>
          )}
        </li>
      ))}
    </ol>
  );
}

function Result(p: { result: ToolResult }) {
  const long = p.result.text.length > 300;
  const text = <pre dir="auto">{p.result.text}</pre>;
  const seen = p.result.picture;
  return (
    <div className="result" data-failed={p.result.failed}>
      {p.result.failed && <Tag tone="wait">{t("Refused or failed")}</Tag>}
      {long ? (
        <details>
          <summary>{plural(p.result.text.length, { one: "Answer, {n} character", other: "Answer, {n} characters" })}</summary>
          {text}
        </details>
      ) : (
        text
      )}
      {seen && <img className="seen" src={`data:${seen.media};base64,${seen.data}`} alt={t("What it looked at: {what}", { what: p.result.text })} />}
    </div>
  );
}
const own: Record<string, string> = { ask: t("Asked people to decide"), helper: t("Asked another agent for help"), plan: t("Said how far it is"), find: t("Looked for what it can do"), finish: t("Reported how it went") };
/** What it asked for, by the names people know. */
function didWhat(use: { name: string; input: unknown }): string {
  const op = (use.input as { operation?: string } | null)?.operation ?? "";
  if (use.name === "use") return op in ops ? titleOf(op as OpName) : op;
  // Programs of one's own have names of their own for these.
  if (use.name.startsWith("mcp__plumbline__")) {
    const name = use.name.slice("mcp__plumbline__".length);
    const known = Object.keys(ops).find((o) => o.replaceAll(".", "_") === name);
    return known ? titleOf(known as OpName) : name;
  }
  const { path = "", text = "" } = (use.input ?? {}) as { path?: string; text?: string };
  switch (use.name) {
    case "run":
    case "Bash":
      return t("Ran a command");
    case "read":
      return t("Read {path}", { path });
    case "search":
      return t("Searched the code for {text}", { text });
    case "write":
      return t("Wrote {path}", { path });
    case "edit":
      return t("Changed {path}", { path });
    case "browse":
      return t("Used the browser");
  }
  return own[use.name] ?? use.name;
}
type BrowserStep = { do: string; on?: string; text?: string };
/** One step in a browser, in words. */
function browsed({ do: act, on = "", text = "" }: BrowserStep): string {
  switch (act) {
    case "go":
      return t("Opened {address}", { address: on });
    case "click":
      return t("Clicked {name}", { name: on });
    case "type":
      return t("Entered “{text}” in {name}", { text, name: on });
    case "press":
      return t("Pressed {key}", { key: on });
    case "wait":
      return t("Waited for “{text}”", { text: on });
    case "size":
      return t("Made the window {size}", { size: on });
  }
  return t("Scrolled");
}
/** The last page that it saw, large enough to follow along while it works (FAC-6). */
function Screen(p: { which: Which; line: number }) {
  const read = useRead("agents.transcript", { ...p.which, from: p.line });
  const part = read.data?.items.find((e) => e.number === p.line)?.part;
  const seen = part && "results" in part ? part.results.findLast((r) => r.picture) : undefined;
  if (!seen?.picture) return null;
  const [title = "", address = ""] = seen.text.split("\n");
  return (
    <figure className="agents-screen">
      <img src={`data:${seen.picture.media};base64,${seen.picture.data}`} alt={t("The page in its browser: {title}", { title })} />
      <figcaption className="small muted">
        <span dir="auto">{title}</span> <span className="mono">{address}</span>
      </figcaption>
    </figure>
  );
}
/** What it asked for in detail: a command as typed, a change as what went and what came. */
function Details(p: { use: { name: string; input: unknown } }) {
  const { command, old, new: next } = (p.use.input ?? {}) as { command?: string; old?: string; new?: string };
  if ((p.use.name === "run" || p.use.name === "Bash") && typeof command === "string") return <pre dir="ltr" className="command">{command}</pre>;
  const { steps } = (p.use.input ?? {}) as { steps?: BrowserStep[] };
  if (p.use.name === "browse" && Array.isArray(steps))
    return (
      <ol className="agents-browsed">
        {steps.map((s, i) => (
          <li key={i} dir="auto">{browsed(s)}</li>
        ))}
      </ol>
    );
  if (p.use.name === "edit" && typeof old === "string" && typeof next === "string")
    return (
      <div className="agents-change" dir="ltr">
        <pre className="went" aria-label={t("Before")}>{old}</pre>
        <pre className="came" aria-label={t("After")}>{next}</pre>
      </div>
    );
  return (
    <details>
      <summary>{t("With")}</summary>
      <pre dir="auto">{JSON.stringify(p.use.input, null, 2)}</pre>
    </details>
  );
}
function Line(p: { entry: TranscriptEntry }) {
  const { part } = p.entry;
  if ("began" in part)
    return (
      <>
        <strong>{t("It was given this task")}</strong>
        <Said text={part.began.task} />
        <details>
          <summary>{t("Its instructions")}</summary>
          <pre dir="auto">{part.began.system}</pre>
        </details>
      </>
    );
  if ("said" in part)
    return (
      <>
        {part.said.unused && <Tag tone="wait" long>{t("Not used: {why}", { why: part.said.unused })}</Tag>}
        {part.said.blocks.map((b, i) =>
          "text" in b ? (
            <Said key={i} text={b.text} />
          ) : "thought" in b ? (
            <div key={i} className="thought">
              <Said text={b.thought} />
            </div>
          ) : (
            <div key={i} className="agents-asked">
              <Wrench aria-hidden="true" />
              <span>{didWhat(b.use)}</span>
              <Details use={b.use} />
            </div>
          ),
        )}
        {part.said.cost > 0 && <span className="small muted">{dollars(part.said.cost)}</span>}
      </>
    );
  if ("results" in part) return part.results.map((r) => <Result key={r.id} result={r} />);
  if ("told" in part)
    return (
      <>
        {part.told.by ? <By of={part.told.by} /> : <strong>{t("Plumbline told it")}</strong>}
        <Said text={part.told.text} />
      </>
    );
  if ("note" in part) return <span className="muted" dir="auto">{fromServer(part.note)}</span>;
  return <OutcomeOf outcome={part.ended} />;
}

/** The line of the record that the address points at, as in `#line-12`. */
function useLine(): number | undefined {
  const n = /^#line-(\d+)$/.exec(useLocation().hash)?.[1];
  return n === undefined ? undefined : Number(n);
}

/** Everything it was told, said, did and got back (FAC-13). */
function Transcript(p: { which: Which }) {
  const line = useLine();
  const [from, setFrom] = useState(Math.max(0, (line ?? 0) - 1));
  const [search, setSearch] = useState("");
  const read = useRead("agents.transcript", { ...p.which, from, ...(search ? { search } : {}) });
  return (
    <div className="transcript">
      <label className="field">
        <span className="label">{t("Search its record")}</span>
        <input
          type="search"
          value={search}
          dir="auto"
          onChange={(e) => {
            setSearch(e.target.value);
            setFrom(0);
          }}
        />
      </label>
      <Loaded read={read}>
        {(page) => (
          <>
            {page.items.length === 0 && <p className="muted">{t("Nothing in its record has these words.")}</p>}
            <ol className="record">
              {page.items.map((e) => (
                <li key={e.number} id={`line-${e.number}`} {...(e.number === line && { "data-here": true })}>
                  <Time at={e.time} style="clock" />
                  <div>
                    <Line entry={e} />
                  </div>
                </li>
              ))}
            </ol>
            <div className="actions">
              {from > 0 && (
                <button type="button" className="button quiet" onClick={() => setFrom(0)}>
                  {t("Back to the beginning")}
                </button>
              )}
              {page.next != null && (
                <button type="button" className="button quiet" onClick={() => setFrom(page.next ?? 0)}>
                  {t("Go on reading")}
                </button>
              )}
            </div>
          </>
        )}
      </Loaded>
    </div>
  );
}

/** Whether it read what someone wrote to it last. */
function Heard(p: { work: AgentWork }) {
  const waits = p.work.unread?.at(-1);
  const heard = p.work.heard;
  if (waits) return <p className="muted" role="status">{rich("Not read yet: {text}", { text: <q key="text" dir="auto">{waits.text}</q> })}</p>;
  if (!heard) return null;
  return <p className="muted" role="status">{rich("Read {when}: {text}", { when: <Time key="when" at={heard.at} />, text: <q key="text" dir="auto">{heard.text}</q> })}</p>;
}

function Steer(p: { which: Which; work: AgentWork; /** What is written in the discussion on the same page reaches it. */ hears: boolean }) {
  const [round, setRound] = useState(0);
  const go = useNavigate();
  return (
    <div className="steer">
      {!p.hears && (
      <Form key={round} op="agents.tell" submit={t("Tell it")} input={(form) => ({ ...p.which, text: String(form.get("text")) })} onDone={() => setRound(round + 1)}>
        <TextField name="text" label={t("Tell it something")} hint={p.work.still ? t("It reads this when its run goes on.") : t("It reads this before it goes on thinking.")} rows={2} required />
      </Form>
      )}
      {!p.hears && <Heard work={p.work} />}
      <div className="actions">
        <FormButton op="agents.set_limit" editing={`run:${p.which.run}`} label={t("Change its limit")} submit={t("Save")} input={(form) => ({ ...p.which, dollars: Number(form.get("dollars")) })}>
          <TextField name="dollars" type="number" label={t("The most it may cost, in dollars")} hint={t("What it cost so far counts.")} required autoFocus defaultValue={String(p.work.limit / 1e6)} />
        </FormButton>
        {p.work.has_machine && !p.work.taken && (
          <FormButton
            op="agents.take_machine"
            input={(form) => ({ ...p.which, minutes: Number(form.get("minutes")) })}
            onDone={(d) => void go(`/workflows/preview/${d.id}`)}
          >
            <p>{t("A terminal opens on the machine it works on, with its files and network, but not its secrets or its access. It waits until you hand the machine back. What is typed and shown is kept in the log.")}</p>
            <SelectField
              name="minutes"
              label={t("Hand it back at the latest after")}
              defaultValue="30"
              options={[
                { value: "30", name: t("30 minutes") },
                { value: "60", name: t("1 hour") },
                { value: "240", name: t("4 hours") },
              ]}
            />
          </FormButton>
        )}
        {!p.work.still && <Act op="runs.pause" input={{ run: p.which.run }} />}
      </div>
      <details>
        <summary>{t("Take it with you")}</summary>
        <Copyable label={t("On your machine")} tell={t("The agent stops, you hold its ticket, and you get the conversation as a file. You see it first.")} value={`plumbline take-work ${p.which.run}`} />
      </details>
    </div>
  );
}

/** The agents it asked for help, each with its own work inside (FAC-10). */
function Helpers(p: { all: AgentWork["helpers"] }) {
  const [open, setOpen] = useState<string>();
  return (
    <section aria-label={t("Who helps it")}>
      <h4>{t("Who helps it")}</h4>
      <ul className="helpers">
        {p.all.map((h) => (
          <li key={h.run}>
            <div className="at-work">
              <RunMark run={{ id: h.run, state: h.state }} />
              <Who id={h.agent} />
              <span className="small muted tabular">{dollars(h.cost)}</span>
            </div>
            <Said text={h.task} />
            <button type="button" className="button quiet" aria-expanded={open === h.run} onClick={() => setOpen(open === h.run ? undefined : h.run)}>
              {open === h.run ? t("Hide its work") : t("Show its work")}
            </button>
            {open === h.run && <AgentStep run={h.run} at={0} item={0} />}
          </li>
        ))}
      </ul>
    </section>
  );
}

/** One agent's step of a run, while it works and afterwards. */
export function AgentStep(p: Which & { unsure?: boolean; hears?: boolean }) {
  // It moves with the clock of the page, and with everything new that the agent does.
  const now = Math.max(useNow(), Date.now());
  const line = useLine();
  const { full } = usePrefs();
  const [open, setOpen] = useState(line !== undefined);
  const which = { run: p.run, at: p.at, item: p.item };
  const read = useRead("agents.work", which);
  return (
    <Loaded read={read}>
      {({ work }) => {
        if (!work) return <p className="muted">{t("The agent has not begun.")}</p>;
        const working = !work.ended_at && work.now !== "";
        const share = work.limit > 0 ? Math.min(1, work.cost / work.limit) : 0;
        return (
          <div className="agent-work">
            <div className="at-work">
              <NamesLead value>
                <Who id={work.agent} />
              </NamesLead>
              {working && (
                <span className="now" role="status">
                  <ArrowRight aria-hidden="true" className="flip" />
                  <span className="mono">{work.now}</span>
                </span>
              )}
            </div>
            {work.taken && (
              <div className="machine-taken" role="status">
                <span>
                  {rich("{who} is at its machine. The agent waits.", { who: <By of={work.taken.by} /> })}
                </span>
                <Link className="button" to={`/workflows/preview/${work.taken.terminal}`}>
                  {t("Go to the terminal")}
                </Link>
                {work.can_steer && <Act op="agents.hand_back" input={which} primary />}
              </div>
            )}
            {work.outcome && <OutcomeOf outcome={work.outcome} unsure={p.unsure ?? false} />}
            <Milestones work={work} working={working} />
            {work.screen != null && <Screen which={which} line={work.screen} />}
            <details open={full}>
              <summary>
                {t("What it took")} <span className="muted">{dollars(work.cost)} · {duration(Math.max(0, (work.ended_at ?? now) - work.started_at))}</span>
              </summary>
            <Facts
              facts={[
                [
                  t("Cost"),
                  <span key="cost" className="agents-share">
                    {t("{cost} of at most {limit}", { cost: dollars(work.cost), limit: dollars(work.limit) })}
                    <progress value={share} max={1} aria-label={t("Part of its limit used")} />
                  </span>,
                ],
                [t("Time"), t("{time}", { time: duration(Math.max(0, (work.ended_at ?? now) - work.started_at)) })],
                [t("Model"), t("{model}, asked {n} times", { model: work.model, n: work.requests })],
                [t("Read and written"), t("{read} and {written} tokens", { read: number(work.used.input + work.used.cache_read + work.used.cache_write), written: number(work.used.output) })],
              ]}
            />
            </details>
            {work.guidance && work.guidance.length > 0 && (
              <details>
                <summary>{plural(work.guidance.length, { one: "Followed {n} file of guidance", other: "Followed {n} files of guidance" })}</summary>
                <ul>
                  {work.guidance.map((g) => (
                    <li key={`${g.repo} ${g.path}`}>
                      <span className="mono">{g.path}</span> <span className="small muted mono">{g.commit.slice(0, 10)}</span>
                    </li>
                  ))}
                </ul>
              </details>
            )}
            {work.helpers.length > 0 && <Helpers all={work.helpers} />}
            {work.can_steer && <Steer which={which} work={work} hears={p.hears ?? false} />}
            <button type="button" className="button quiet" aria-expanded={open} onClick={() => setOpen(!open)}>
              {open ? t("Hide its record") : t("Show its record")}
            </button>
            {open && <Transcript which={which} />}
          </div>
        );
      }}
    </Loaded>
  );
}

const kinds: Record<StepRun["kind"], string> = {
  command: t("Command"),
  deploy: t("Deployment"),
  preview: t("Preview"),
  workbench: t("Workbench"),
  agent: t("Agent"),
  ask: t("Question"),
  act: t("Action in Plumbline"),
  call: t("Call to another service"),
  wait: t("Wait"),
  workflow: t("Another workflow"),
};

/** What people and the agents of this run say to each other, with the questions that wait for an answer (FAC-8). */
function Talk(p: { run: string }) {
  const Discussion = useAreas().find((a) => a.discusses?.includes("run"))?.discussion;
  if (!Discussion) return null;
  return (
    <section>
      <h4>{t("Questions and discussion")}</h4>
      <Suspense>
        <Discussion subject={`run:${p.run}`} />
      </Suspense>
    </section>
  );
}

/** A run, opened where it was seen. */
export function RunInPlace(p: { run: string }) {
  // Its steps and flags are read apart, and each would push down what is under it.
  const body = useRef<HTMLDivElement>(null);
  useSettled(body);
  return (
    <div className="dialog-body run-in-place" ref={body}>
      <RunParts run={p.run} />
    </div>
  );
}
function RunParts(p: { run: string }) {
  const read = useRead("runs.get", { run: p.run });
  const flags = useRead("flags.list", { run: p.run }, read.data?.run.has_agent === true).data?.items ?? [];
  // With one agent at work, the discussion is where people talk to it. With several, each has a box of its own.
  const hears = useRead("chat.hears", { conversation: `run:${p.run}` }, read.data?.run.has_agent === true).data?.agents.filter((a) => a.reads).length === 1;
  const unsure = flags.some((f) => f.decisions.at(-1)?.harmless !== true);
  return (
    <Loaded read={read}>
      {({ run, steps }) => {
        const about = (run.cause.event as { subject?: string } | null)?.subject;
        const over = run.ended_at != null;
        return (
          <>
            <div className="at-work">
              <RunMark run={run} />
              <h3>
                <bdi>{run.name}</bdi>
              </h3>
              {about && <Reference subject={about} />}
              {run.untrusted && <Tag tone="wait">{t("Read something from outside")}</Tag>}
            </div>
            {run.note && <p className="muted">{fromServer(run.note)}</p>}
            {flags.length > 0 && (
              <Rows label={t("Odd behavior")} cells={3}>
                {flags.map((f) => (
                  <FlagRow key={f.id} flag={f} />
                ))}
              </Rows>
            )}
            {run.state === "waiting" && <Talk run={run.id} />}
            <ol className="run-steps">
              {steps.map((s) => (
                <li key={`${s.at}:${s.item}`} data-kind={s.kind}>
                  <div className="at-work">
                    <StepMark state={s.stood ? "waiting" : s.state} />
                    <strong dir="auto">{s.name || s.id}</strong>
                    <span className="small muted">{kinds[s.kind]}</span>
                  </div>
                  {s.note && s.kind !== "agent" && <p className="small muted" dir="auto">{fromServer(s.note)}</p>}
                  {s.kind === "agent" && s.items == null && s.attempt > 0 ? <AgentStep run={s.run} at={s.at} item={s.item} unsure={unsure} hears={hears} /> : s.kind === "agent" && s.note && <p className="small muted" dir="auto">{fromServer(s.note)}</p>}
                </li>
              ))}
            </ol>
            {run.state !== "waiting" && <Talk run={run.id} />}
            {run.has_agent && <CorrectionsOfRun run={run.id} over={over} />}
            <div className="actions">
              {run.state === "paused" && <Act op="runs.resume" input={{ run: run.id }} primary />}
              {!over && <Act op="runs.cancel" input={{ run: run.id }} />}
              {over && !run.within && <Act op="runs.rerun" input={{ run: run.id }} />}
            </div>
          </>
        );
      }}
    </Loaded>
  );
}
