// The live page of one run (WF-14). Checks, deployments and agents all look like this.
import { Bot, ChevronRight, Download, FileText, Lightbulb } from "lucide-react";
import { type ReactNode, useState } from "react";
import { Link, useLocation, useNavigate, useParams } from "react-router";
import { fileUrl, useAll, useRead } from "../../api/client";
import type { Artifact, LikelyCause, Ops, Run, RunPauseCause, StepRun } from "../../api/ops.gen";
import { fromServer, number, plural, rich, shortDate, t } from "../../text";
import { About, Act, By, EvidenceOf, Facts, Loaded, More, ObjectPage, OutcomeOf, PartlyMark, Preview, Reference, RunMark, Said, Section, Side, StatusMark, Tag, Time, Who, outcomeIn, useNow } from "../../ui";
import { CorrectionsOfRun } from "../agents/Corrections";
import { RunAtLimit } from "../agents/Limits";
import { Cause, Commit, Lasted, PlaceName, PlainLink, Told, Took, Untrusted, dollars, eventOf, itemName, inPlace, size } from "./common";
import { Log, lineAddress } from "./Log";
import { StepMark } from "./marks";
import { OpenTerminal } from "./Previews";
import { TestResults } from "./Tests";
import { Conditions, WouldDo, expected } from "./Try";

type Detail = Ops["runs.get"]["output"];
const over = (s: Run["state"]): boolean => ["succeeded", "failed", "cancelled"].includes(s);

const pauses: Record<RunPauseCause, string> = {
  person: t("Paused by hand"),
  budget: t("Paused, because a budget cannot cover the next step"),
  emergency: t("Paused by an emergency stop"),
  owner: t("Paused, because nobody is accountable for its workflow"),
  parent: t("Paused with the run that started it"),
  steered: t("Paused together with all agent work here"),
  model: t("Paused, because a model does not answer. It goes on by itself once that does"),
  author: t("Paused, because an agent that added or changed what runs here is paused or gone"),
};

/** An agent in it used up what its task may, so that only more for this task helps. Says of what. */
const usedUp = (r: Run): string | undefined => {
  const short = r.stands?.short ?? r.pause?.short;
  if (short === "step:requests") return r.stands ? t("Waits, because it asked its model as often as it may") : t("Paused, because it asked its model as often as it may");
  if (short === "step:time") return r.stands ? t("Waits, because it worked as long as it may") : t("Paused, because it worked as long as it may");
  if (short !== "step:" && short !== `run:${r.id}`) return undefined;
  return r.stands ? t("Waits, because it cost all that it may") : t("Paused, because it cost all that it may");
};

/** The program of an agent waits on its machine, where its files are, until it gets more or its model answers. */
function Stands(p: { stands: NonNullable<Run["stands"]>; atLimit: string | undefined }) {
  return (
    <div className="notice boxed" role="status">
      <p>{p.atLimit ?? (p.stands.short === "step:model" ? t("Waits, because its model does not answer. It goes on by itself once that does.") : t("Waits, because a budget cannot cover its next step"))}</p>
      <p className="muted">{rich("Its machine is kept until {when}", { when: <Time at={p.stands.until} /> })}</p>
    </div>
  );
}

/** Everything that keeps it paused, which has to be gone before it goes on (LIFE-4). */
function Paused(p: { pause: NonNullable<Run["pause"]>; atLimit: string | undefined; still: boolean }) {
  const all = [p.pause, ...(p.pause.also ?? [])];
  const until = p.pause.machine_until;
  const one = (c: (typeof all)[number]) => (
    <>
      <span>{(c.cause === "budget" && p.atLimit) || pauses[c.cause]}</span> {c.by && <By of={c.by} />}
      {c.cause === "steered" && p.pause.steering && <> <Reference subject={`steering:${p.pause.steering}`} plain /></>}
    </>
  );
  return (
    <div className="notice boxed" role="status">
      {all.length === 1 ? (
        <p>{one(p.pause)}</p>
      ) : (
        <>
          <strong>{t("Paused for more than one reason")}</strong>
          <ul className="workflows-pauses">
            {all.map((c) => (
              <li key={c.cause}>{one(c)}</li>
            ))}
          </ul>
          <p>{t("It goes on when none of them is left.")}</p>
        </>
      )}
      {until && <p className="muted">{p.still ? rich("Its machine holds still until {when}, with everything on it.", { when: <Time at={until} /> }) : rich("Its machine was given up {when}, with everything that was not pushed.", { when: <Time at={until} /> })}</p>}
      {all.every((c) => c.cause !== "emergency" && c.cause !== "steered") && all.some((c) => c.cause !== "model") && (
        <p className="muted">{p.atLimit ? rich("If nobody gives it more, it is cancelled {when}", { when: <Time at={p.pause.until} /> }) : rich("If nobody resumes it, it is cancelled {when}", { when: <Time at={p.pause.until} /> })}</p>
      )}
    </div>
  );
}

const causes: Record<LikelyCause["kind"], string> = {
  change: t("Something in this version"),
  before: t("It failed before this version too"),
  unreliable: t("A test that cannot be relied on"),
  settings: t("How the step is set up"),
  // The signs are shown, without saying more than they do.
  unclear: "",
};

/** The likely cause, with what it goes by (CI-9). */
function Why(p: { run: Run; steps: StepRun[] }) {
  const why = useRead("runs.explain", { run: p.run.id }).data;
  // What only repeats the step's own words, which stand beside the step, explains nothing.
  const telling = (why?.causes ?? []).filter((c) => c.kind !== "unclear" || c.lines.length + c.tests.length + c.files.length > 0 || c.text !== p.steps.find((s) => s.at === c.at && s.item === c.item)?.note);
  if (telling.length === 0) return null;
  return (
    <Section title={t("Why it probably failed")} actions={<Tag>{t("A suggestion")}</Tag>}>
      <ul className="workflows-causes">
        {telling.map((c) => (
          <li key={`${c.at}-${c.item}`}>
            <strong>
              <Lightbulb aria-hidden="true" />
              {causes[c.kind]}
              {causes[c.kind] ? (
                <span className="muted">
                  <bdi>{c.step}</bdi>
                </span>
              ) : (
                <bdi>{c.step}</bdi>
              )}
            </strong>
            <p>{fromServer(c.text)}</p>
            {c.lines.length > 0 && (
              <pre className="workflows-quoted">
                {c.lines.map((l) => (
                  <a key={l.n} href={`#${lineAddress(c, l.n)}`}>
                    <span className="log-number">{l.n}</span>
                    {l.text}
                  </a>
                ))}
              </pre>
            )}
            {(c.tests.length > 0 || c.files.length > 0) && (
              <ul className="signs mono small">
                {c.tests.map((x) => (
                  <li key={x}>{x}</li>
                ))}
                {c.files.map((f) => (
                  <li key={f.path}>
                    {f.path}
                    {f.line ? `:${f.line}` : ""} {f.changed && <Tag tone="active">{t("Changed here")}</Tag>}
                  </li>
                ))}
              </ul>
            )}
          </li>
        ))}
      </ul>
    </Section>
  );
}

const repairer = (agent: string, place: string) => `name = "Fix what failed"
about = "An agent finds the cause of a failed run and says how to repair it"
on = [{ by_hand = true }]
inputs = [{ name = "run", about = "The run that failed" }]
may = { write = ["${place}"] }

[[steps]]
id = "fix"
agent = { agent = "${agent}", task = "Find out why the run {{ inputs.run }} failed. If the code is at fault, propose a change on a branch of its own. If not, say what has to change instead." }
`;
/** Hands the failure to an agent, through a workflow, so that its limits and access are known (CI-9). */
function AskAgent(p: { run: Run }) {
  const go = useNavigate();
  const helpers = useRead("runs.helpers", { run: p.run.id }).data?.items;
  const agents = useRead("agents.list", {}, helpers?.length === 0).data;
  if (!helpers) return null;
  const first = agents?.items.find((a) => !a.outside && !a.paused);
  return (
    <div className="actions">
      {helpers.slice(0, 3).map((w) => (
        <Act key={w.id} op="workflows.start" icon={Bot} label={t("Ask an agent: {name}", { name: w.name })} input={{ workflow: w.id, inputs: { run: p.run.id as never } }} onDone={(r) => void go(`/workflows/run/${r.id}`)} />
      ))}
      {helpers.length === 0 && first && (
        <Link className="button" to={inPlace("/workflows/new", p.run.place)} state={{ text: repairer(first.member.id, p.run.place) }}>
          <Bot aria-hidden="true" />
          {t("Let an agent fix failures like this")}
        </Link>
      )}
    </div>
  );
}

const VIEWED = /^(image|video|audio)\//;
function Files(p: { files: Artifact[] }) {
  return (
    <ul className="workflows-files">
      {p.files.map((f) => (
        <li key={`${f.step}/${f.item}/${f.attempt}/${f.name}`}>
          <a href={fileUrl(f.file)} target="_blank" rel="noreferrer">
            {VIEWED.test(f.media) || /^text\//.test(f.media) || f.media === "application/pdf" ? <FileText aria-hidden="true" /> : <Download aria-hidden="true" />}
            <span className="mono">{f.name}</span>
          </a>
          {f.format && <Tag><bdi>{f.format}</bdi></Tag>}
          <span className="muted small">{t("{size}, kept until {day}", { size: size(f.size), day: shortDate(f.until) })}</span>
          <Link className="small" to={`/workflows/origin?hash=${f.hash}`}>
            {t("Where it came from")}
          </Link>
          {f.media.startsWith("image/") && <img src={fileUrl(f.file)} alt={f.name} loading="lazy" />}
          {/* biome-ignore lint/a11y/useMediaCaption: it was recorded by a machine, without sound. */}
          {f.media.startsWith("video/") && <video src={fileUrl(f.file)} controls preload="metadata" />}
        </li>
      ))}
    </ul>
  );
}

function Output(p: { value: unknown }) {
  const v = p.value;
  if (v === null || v === undefined || v === "" || (typeof v === "object" && Object.keys(v).length === 0)) return null;
  return (
    <div>
      <h3>{t("Output")}</h3>
      <pre className="output">{typeof v === "string" ? v : JSON.stringify(v, null, 2)}</pre>
    </div>
  );
}

function Inside(p: { run: Run; step: StepRun; detail: Detail; files: Artifact[] }) {
  const s = p.step;
  const [attempt, setAttempt] = useState<number>();
  const live = s.state === "running";
  const { hash } = useLocation();
  const shown = attempt ?? s.attempt;
  const says = p.detail.definition.steps?.[s.at];
  const reported = s.kind === "agent" ? outcomeIn(s.output) : undefined;
  // With an earlier result there was no command here, so there is no log and nothing to open.
  const logs = !s.items && !s.would && !s.reused_from && (s.kind === "command" || s.kind === "agent") && s.attempt > 0;
  const written = (
    <>
      {logs && s.attempt > 1 && (
        <fieldset className="workflows-choice">
          <legend className="unseen">{t("Attempt")}</legend>
          {Array.from({ length: s.attempt }, (_, i) => i + 1).map((n) => (
            <button key={n} type="button" aria-pressed={n === shown} onClick={() => setAttempt(n)}>
              {t("Attempt {n}", { n })}
            </button>
          ))}
        </fieldset>
      )}
      {logs && <Log key={shown} run={s.run} at={s.at} item={s.item} attempt={shown} live={live && shown === s.attempt} failed={s.state === "failed"} label={t("Log of {step}", { step: s.name })} />}
    </>
  );
  return (
    <div className="step-inside">
      {s.note && !s.reused_from && (
        <p>
          {s.kind === "act" ? <Said text={s.note} /> : <Told text={s.note} />}
        </p>
      )}
      {s.state === "pending" && s.note && (s.kind === "command" || s.kind === "agent") && (
        <p>
          <Link className="button" to="/workflows/machines">{t("Machines")}</Link>
        </p>
      )}
      {s.reused_from && (
        <p>
          {p.run.trial
            ? rich("It took the result that it had in {run}.", { run: <Reference subject={`run:${s.reused_from}`} plain /> })
            : rich("The result of {run} was used again, because nothing that it depends on had changed.", { run: <Reference subject={`run:${s.reused_from}`} plain /> })}
        </p>
      )}
      {(s.reached?.length ?? 0) > 0 && (
        <p className="muted">
          {t("It was connected to {hosts}. What comes from there can be anything, so later steps of this run are given no secrets, and what the run makes counts as from outside.", { hosts: s.reached?.join(", ") ?? "" })}
        </p>
      )}
      <WouldDo step={s} />
      {s.state === "waiting" && says?.ask && (
        <p>
          <bdi>{says.ask.question}</bdi>
        </p>
      )}
      {s.decision && <Reference subject={`decision:${s.decision}`} />}
      {s.child && <Reference subject={`run:${s.child}`} />}
      {s.deployment && <Reference subject={`deployment:${s.deployment}`} />}
      {s.door && <Reference subject={`preview:${s.door}`} />}
      {s.kind === "command" && !s.items && !s.would && !s.reused_from && s.attempt > 0 && over(p.run.state) && !p.run.deploys && !p.run.behind && <OpenTerminal step={s} />}
      {s.state === "unknown" && (
        <div className="workflows-fact-actions">
          <Act op="runs.record_step" input={{ run: s.run, at: s.at, item: s.item, done: true }} label={t("It was done")} />
          <Act op="runs.record_step" input={{ run: s.run, at: s.at, item: s.item, done: false }} label={t("It was not done")} />
        </div>
      )}
      {s.kind === "agent" && logs && (
        <p>
          <Link className="button" to={`/agents/run/${s.run}`}>{over(p.run.state) ? t("See what it did") : t("Watch or steer it")}</Link>
        </p>
      )}
      {/* What an agent did is in its record. The log has only what its commands wrote, which is often nothing. */}
      {s.kind === "agent" && logs ? (
        <details open={hash.startsWith("#log-")}>
          <summary>{t("What its commands wrote")}</summary>
          {written}
        </details>
      ) : (
        written
      )}
      {p.files.length > 0 && <Files files={p.files} />}
      {!s.items && (reported ? <OutcomeOf outcome={reported} heading="h3" /> : !(s.kind === "act" && s.state === "failed" && s.note) && !(s.kind === "ask" && s.would) && <Output value={s.output} />)}
    </div>
  );
}

/** Where a step was in the time of the whole run, so that what it waited for can be seen. */
function Bar(p: { step: StepRun; from: number; until: number }) {
  const { started_at, ended_at, state } = p.step;
  if (!started_at) return <span className="length" aria-hidden="true" />;
  const all = Math.max(1, p.until - p.from);
  const start = Math.max(0, (started_at - p.from) / all);
  const span = Math.max(0.004, ((ended_at ?? p.until) - started_at) / all);
  return (
    <span className="length" aria-hidden="true">
      <i data-state={state} style={{ marginInlineStart: `${Math.min(99.5, start * 100)}%`, inlineSize: `${Math.min(1 - start, span) * 100}%` }} />
    </span>
  );
}

function Step(p: { run: Run; step: StepRun; detail: Detail; files: Artifact[]; from: number; until: number; open: boolean; onToggle: () => void; children?: ReactNode }) {
  const s = p.step;
  const id = `step-${s.at}-${s.item}`;
  const item = s.item > 0;
  // One that is done several times costs what all of them do.
  const cost = p.detail.steps.reduce((sum, x) => sum + (x.at === s.at && (x.item === s.item || !item) ? x.cost : 0), 0);
  return (
    <li className="workflows-step" id={id} data-state={s.state} data-item={item}>
      <button type="button" className="step-line" aria-expanded={p.open} aria-controls={`${id}-inside`} onClick={p.onToggle}>
        <ChevronRight aria-hidden="true" className="flip chevron" />
        <span className="step-name" dir="auto">
          {item ? itemName(s.each) || t("Part {n}", { n: s.item }) : s.name}
        </span>
        {s.reused_from && <Tag>{t("Reused")}</Tag>}
        {s.items ? <span className="muted small">{plural(s.items, { one: "{n} time", other: "{n} times" })}</span> : null}
        <Bar {...p} />
        <span className="step-time small">{s.started_at && <Took from={s.started_at} to={s.ended_at} />}</span>
        <span className="step-cost small">{cost > 0 && <span title={t("What it cost")}>{dollars(cost)}</span>}</span>
        {s.would && s.state === "succeeded" ? <StatusMark mark="dashed">{t("Not done")}</StatusMark> : s.kind === "agent" && s.state === "succeeded" && outcomeIn(s.output)?.outcome === "partly" ? <PartlyMark /> : <StepMark state={s.stood ? "waiting" : s.state} />}
      </button>
      <div id={`${id}-inside`} hidden={!p.open}>
        {p.open && <Inside run={p.run} step={s} detail={p.detail} files={p.files} />}
        {p.children}
      </div>
    </li>
  );
}

const named = (hash: string): string | undefined => /^#(?:step|log)-(\d+-\d+)/.exec(hash)?.[1];

function Steps(p: { detail: Detail; files: Artifact[] }) {
  const { run, steps } = p.detail;
  const now = useNow();
  const { hash } = useLocation();
  const [toggled, setToggled] = useState<Record<string, boolean>>({});
  const from = run.started_at ?? run.created_at;
  const until = run.ended_at ?? Math.max(now, Date.now());
  const key = (s: StepRun) => `${s.at}-${s.item}`;
  const leaves = steps.filter((s) => !s.items);
  // One opens by itself: the one in the address, the first that failed, or the one being done.
  const main = named(hash) ?? key(leaves.find((s) => s.state === "failed") ?? leaves.find((s) => s.state === "unknown" || s.state === "running" || s.state === "waiting") ?? ({ at: -1, item: 0 } as StepRun));
  const isOpen = (s: StepRun) => toggled[key(s)] ?? (Boolean(s.would) || key(s) === main || (s.item === 0 && Boolean(s.items) && main.startsWith(`${s.at}-`)));
  const one = (s: StepRun, children?: ReactNode) => (
    <Step
      key={key(s)}
      run={run}
      step={s}
      detail={p.detail}
      files={p.files.filter((f) => f.step === s.id && f.item === s.item)}
      from={from}
      until={until}
      open={isOpen(s)}
      onToggle={() => setToggled({ ...toggled, [key(s)]: !isOpen(s) })}
    >
      {children}
    </Step>
  );
  return (
    <Section title={t("Steps")}>
      <ol className="workflows-steps">
        {steps
          .filter((s) => s.item === 0)
          .sort((a, b) => a.at - b.at)
          .map((s) => {
            const items = steps.filter((x) => x.at === s.at && x.item > 0).sort((a, b) => a.item - b.item);
            return one(s, items.length > 0 && <ol className="workflows-steps">{items.map((x) => one(x))}</ol>);
          })}
      </ol>
    </Section>
  );
}

/** An action that was refused is repaired in the workflow. What a command says is about the code. */
const refusedIn = (d: Detail) => (d.run.state === "failed" ? d.steps.find((s) => s.kind === "act" && s.state === "failed" && s.note) : undefined);

/** Whether the workflow was changed since, so that the same again can go by the repair. */
function useChanged(run: Run): boolean {
  const now = useRead("workflows.get", { workflow: run.workflow }, run.state === "failed" && !run.contents && !run.edited && !run.trial).data?.workflow.version;
  return now !== undefined && now > run.version;
}

function Refused(p: { step: StepRun; run: Run }) {
  const changed = useChanged(p.run);
  return (
    <div className="run-refused">
      <p className="run-note" data-state="failed">
        <strong>
          <bdi>{p.step.name}</bdi>
        </strong>{" "}
        <Said text={p.step.note} />
      </p>
      {!p.run.trial && !changed && (
        <Link className="button primary" to={`/workflows/w/${p.run.workflow}/text`}>
          {t("Change the workflow")}
        </Link>
      )}
    </div>
  );
}

function Actions(p: { detail: Detail }) {
  const { run, at } = p.detail;
  const go = useNavigate();
  const expect = { subject: `run:${run.id}`, version: at };
  const open = (r: Run) => void go(`/workflows/run/${r.id}`);
  const changed = useChanged(run);
  if (!over(run.state))
    return (
      <>
        {run.stands && <RunAtLimit run={usedUp(run) ? run.id : undefined}>{null}</RunAtLimit>}
        {run.state === "paused" ? <RunAtLimit run={usedUp(run) ? run.id : undefined}><Act op="runs.resume" input={{ run: run.id }} primary /></RunAtLimit> : run.state !== "cancelling" && <Act op="runs.pause" input={{ run: run.id }} expect={expect} />}
        {run.state !== "cancelling" && <Act op="runs.cancel" input={{ run: run.id }} />}
      </>
    );
  if (run.deploys || run.behind) return null;
  if (run.trial)
    return (
      <Link className="button primary" to={`/workflows/w/${run.workflow}/test`}>
        {t("Test again")}
      </Link>
    );
  return (
    <>
      {run.state !== "succeeded" && <Act op="runs.rerun" input={{ run: run.id, from_failed: true, ...(changed ? { changed } : {}) }} label={changed ? t("Run again with the change") : t("Run again from the failure")} primary={changed || !refusedIn(p.detail)} onDone={open} />}
      <Act op="runs.rerun" input={{ run: run.id }} {...(run.state === "succeeded" ? {} : { label: t("Run all again") })} onDone={open} />
    </>
  );
}

/** What came of the work of agents, before how it was done: what a person should look at, and what each agent reported. */
function Went(p: { detail: Detail }) {
  const { run, steps } = p.detail;
  const flags = useRead("flags.list", { run: run.id }, run.has_agent).data?.items ?? [];
  const reports = steps.flatMap((s) => {
    const outcome = s.kind === "agent" && !s.items ? outcomeIn(s.output) : undefined;
    return outcome ? [{ s, outcome }] : [];
  });
  return (
    <>
      {flags.length > 0 && (
        <Section title={t("Odd behavior")}>
          <ul className="workflows-flags">
            {flags.map((f) => (
              <li key={f.id}>
                <h3>
                  <Link to={`/agents/flag/${f.id}`} dir="auto">
                    {f.title}
                  </Link>
                </h3>
                <Preview subject={`flag:${f.id}`} />
              </li>
            ))}
          </ul>
        </Section>
      )}
      {reports.length > 0 && (
        <Section title={reports.length === 1 ? t("What the agent reported") : t("What the agents reported")}>
          {reports.map(({ s, outcome }) => (
            <div key={`${s.at}-${s.item}`} className="workflows-report">
              {reports.length > 1 && <h3 dir="auto">{s.item > 0 ? `${s.name}: ${itemName(s.each) || number(s.item)}` : s.name}</h3>}
              <OutcomeOf outcome={outcome} heading={reports.length > 1 ? "h4" : "h3"} unsure={flags.some((f) => f.decisions.at(-1)?.harmless !== true)} />
            </div>
          ))}
        </Section>
      )}
      {run.has_agent && <CorrectionsOfRun run={run.id} over={run.ended_at != null} />}
    </>
  );
}

export function OneRun() {
  const { id = "" } = useParams();
  const read = useRead("runs.get", { run: id });
  const files = useAll("runs.files", { run: id });
  return (
    <Loaded read={read}>
      {(d) => {
        const { run, money, definition } = d;
        const event = eventOf(run);
        const refused = refusedIn(d);
        const inputs = Object.entries(run.inputs as Record<string, unknown>);
        const facts: [string, ReactNode][] = [
          [t("Workflow"), <Reference key="w" subject={`workflow:${run.workflow}`} plain />],
          [t("Version"), run.trial?.changed ? t("Text that is not saved") : run.edited ? t("{n}, from its branch", { n: run.version }) : number(run.version)],
          [t("Where"), <PlaceName key="p" scope={run.place} />],
          ...(run.contents ? [[t("Commit"), <Link key="c" to={`/workflows/checks/${run.contents.repo}/${run.contents.commit}`} title={t("All checks on this version")}><Commit id={run.contents.commit} /></Link>] as [string, ReactNode]] : []),
          ...(event?.subject && !event.subject.startsWith("repo:") && event.subject !== `workflow:${run.workflow}` ? [[t("About"), <About key="e" subject={event.subject} />] as [string, ReactNode]] : []),
          ...(event?.actor ? [[t("Caused by"), <Who key="a" id={event.actor} />] as [string, ReactNode]] : []),
          [t("Started"), <Time key="t" at={run.started_at ?? run.created_at} />],
          [t("Worked for"), run.since ? <Took from={run.since - run.worked} /> : <Lasted ms={run.worked} />],
        ];
        return (
          <ObjectPage
            key={run.id}
            subject={`run:${run.id}`}
            title={run.name}
            crumbs={[
              { name: t("Workflows"), to: "/workflows/runs" },
              { name: definition.name, to: `/workflows/w/${run.workflow}` },
            ]}
            status={<RunMark run={run} />}
            facts={
              <>
                <span>
                  <Cause run={run} />
                </span>
                {run.untrusted && <Untrusted />}
                {run.started_at && <Took from={run.started_at} to={run.ended_at} />}
                {run.trial ? <span className="tabular">{t("Would cost about {amount}", { amount: dollars(expected(d.steps)) })}</span> : money && <span className="tabular">{dollars(money.spent)}</span>}
              </>
            }
            actions={<Actions detail={d} />}
            side={
              <>
                <Side title={t("About this run")}>
                  <Facts facts={facts} />
                </Side>
                {inputs.length > 0 && (
                  <Side title={t("Given")}>
                    <Facts named facts={inputs.map(([k, v]) => [k, <bdi key={k}>{typeof v === "string" ? v : JSON.stringify(v)}</bdi>])} />
                  </Side>
                )}
                {money && (
                  <Side title={t("Cost")}>
                    <Money money={money} />
                  </Side>
                )}
              </>
            }
          >
            {run.stands && <Stands stands={run.stands} atLimit={usedUp(run)} />}
            {run.pause && !over(run.state) && (
              <Paused pause={run.pause} atLimit={usedUp(run)} still={d.steps.some((s) => s.stood)} />
            )}
            {refused && <Refused step={refused} run={run} />}
            {run.note && !run.pause && !refused && (
              <p className="run-note" data-state={run.state}>
                <Told text={run.note} /> {run.ahead && <PlainLink to={`/workflows/run/${run.ahead}`}>{t("Open that run")}</PlainLink>}
              </p>
            )}
            {d.led_by.length > 1 && (
              <nav aria-label={t("What led here")}>
                <ol className="workflows-chain">
                  {d.led_by.map((r) => (
                    <li key={r.run}>
                      <PlainLink to={`/workflows/run/${r.run}`}>
                        <bdi>{r.name}</bdi>
                      </PlainLink>
                    </li>
                  ))}
                  <li aria-current="page">
                    <bdi>{run.name}</bdi>
                  </li>
                </ol>
              </nav>
            )}
            <Conditions run={run} definition={definition} />
            {over(run.state) && <Went detail={d} />}
            {run.state === "failed" && !run.trial && (
              <>
                <Why run={run} steps={d.steps} />
                {!refused && <AskAgent run={run} />}
              </>
            )}
            <Steps detail={d} files={files.data?.items ?? []} />
            <MadeByRun run={run.id} workflow={run.workflow} />
            <TestResults run={run.id} workflow={run.workflow} parts={d.steps} />
            <EvidenceOf subject={`run:${run.id}`} />
            <AllFiles run={run.id} />
          </ObjectPage>
        );
      }}
    </Loaded>
  );
}

/** How much of what may be spent is spent, and set aside for work in progress. */
export function Money(p: { money: NonNullable<Detail["money"]> }) {
  const { limit, spent, aside } = p.money;
  const share = (n: number) => ({ inlineSize: `${limit > 0 ? Math.min(100, (100 * n) / limit) : 0}%` });
  return (
    <div className="money">
      <span className="workflows-share" aria-hidden="true">
        <i data-tone={spent + aside >= limit ? "bad" : "text"} style={share(spent)} />
        <i style={share(aside)} />
      </span>
      <span className="tabular">{t("{spent} of {limit}", { spent: dollars(spent), limit: dollars(limit) })}</span>
      {aside > 0 && <span className="muted tabular">{t("{amount} set aside for what is being done", { amount: dollars(aside) })}</span>}
    </div>
  );
}

/** What there is now because of the run, apart from files (WF-14). */
function MadeByRun(p: { run: string; workflow: string }) {
  // That its own workflow works or fails is said above.
  const all = useAll("runs.made", { run: p.run }).data?.items.filter((m) => m.subject !== `workflow:${p.workflow}`) ?? [];
  const list = (title: string, some: typeof all) =>
    some.length > 0 && (
      <Section title={title}>
        <ul className="workflows-made">
          {some.map((m) => (
            <li key={m.subject}>
              <Reference subject={m.subject} />
            </li>
          ))}
        </ul>
      </Section>
    );
  return (
    <>
      {list(t("What it made"), all.filter((m) => m.new))}
      {list(t("What else it changed"), all.filter((m) => !m.new))}
    </>
  );
}

function AllFiles(p: { run: string }) {
  const [more, setMore] = useState(false);
  const read = useAll("runs.files", { run: p.run });
  const all = read.data?.items ?? [];
  if (all.length === 0) return null;
  const shown = more ? all : all.slice(0, 8);
  return (
    <Section title={t("Files")}>
      <Files files={shown} />
      <More next={shown.length < all.length ? "more" : null} onMore={() => setMore(true)} />
    </Section>
  );
}
