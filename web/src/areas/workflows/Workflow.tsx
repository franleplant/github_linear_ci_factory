// One workflow: its runs, its text and versions, and what it considered.
import { FlaskConical, Play, Save } from "lucide-react";
import { type ReactNode, useDeferredValue, useEffect, useRef, useState } from "react";
import { Link, useLocation, useNavigate, useParams } from "react-router";
import { useAct, useAll, useRead } from "../../api/client";
import { type ConsideredEvent, type WorkflowLacks, type NotStartedReason, type Ops, type Scope, type WorkflowDefinition, type WorkflowProblem } from "../../api/ops.gen";
import { fromServer, list, number, plural, rich, t } from "../../text";
import { Questions, Act, By, Facts, FormButton, HereAgain, Loaded, More, Notice, ObjectPage, Page, Reference, RefusalText, Side, StatusMark, Tabs, Tag, TextField, Time, Who, WithNames, toast, useCommand, useKept } from "../../ui";
import "../agents/agents.css";
import { Canvas } from "../agents/Canvas";
import { allow } from "../agents/graph";
import { WorkflowCostsMore } from "../agents/Jump";
import { sayEvent, sayTrigger, sayWhy } from "../agents/moments";
import { Describe } from "../agents/Describe";
import { Changed } from "./Changed";
import { Editor } from "./Editor";
import { RunPages } from "./rows";
import { NewerParts } from "./Components";
import { ChoosePlace, PlaceName, PlainLink, useWhere } from "./common";
import { InputField, inputsOf } from "./inputs";
import { WorkflowMark } from "./marks";
import { Money } from "./Run";
import { TryIt } from "./Try";
import { Failing } from "./Problems";
import { Trust } from "./Trust";
import { starters, startersFor } from "./starters";

type Detail = Ops["workflows.get"]["output"];

/** Checks a text a moment after the last change. The answer before stays until the next. */
function useChecked(place: string, text: string) {
  const [settled, setSettled] = useState(text);
  useEffect(() => {
    const timer = setTimeout(() => setSettled(text), 250);
    return () => clearTimeout(timer);
  }, [text]);
  const now = useRead("workflows.check", { place, text: settled });
  // What was found last stays until the next answer. Without it the drawing would close whatever is open in it.
  const [found, setFound] = useState(now.data);
  useEffect(() => {
    if (now.data) setFound(now.data);
  }, [now.data]);
  return { read: now, checked: useDeferredValue(now.data ?? found) };
}

/** What a workflow could do, in words, for whoever turns it on (WF-9). */
export function Abilities(p: { all: string[] }) {
  return (
    <ul className="abilities">
      {p.all.map((a) => (
        <li key={a}>
          <WithNames text={fromServer(a)} />
        </li>
      ))}
    </ul>
  );
}

/** What it does not do, where its writer could think that it does. Nothing is wrong with it. */
function Notes(p: { all: string[] }) {
  return p.all.map((n) => (
    <Notice key={n} title={t("You might expect more")}>
      <p>{fromServer(n)}</p>
    </Notice>
  ));
}

/** Whether it can be saved as it is, in a few words. */
function Verdict(p: { problems: WorkflowProblem[] }) {
  const n = p.problems.length;
  return (
    <StatusMark mark={n ? "failed" : "done"} tone={n ? "bad" : "good"}>
      {n ? plural(n, { one: "{n} mistake", other: "{n} mistakes" }) : t("No mistakes found")}
    </StatusMark>
  );
}

function Problems(p: { problems: WorkflowProblem[] }) {
  if (p.problems.length === 0) return null;
  return (
    <ul className="workflows-problems">
      {p.problems.map((x, i) => (
        <li key={i}>
          {(x.line || x.step != null) && (
            <span className="muted">
              {x.line ? t("Line {n}", { n: x.line }) : t("Step {n}", { n: (x.step ?? 0) + 1 })}
              {x.field && (
                <>
                  {" "}
                  <span className="mono">{x.field}</span>
                </>
              )}
            </span>
          )}{" "}
          {fromServer(x.message)}
        </li>
      ))}
    </ul>
  );
}

type By = "drawing" | "text";
const REMEMBERED = "workflow-shown-as";
/** Whoever prefers one of the two finds it the next time as well. */
function useShownAs(): [By, (by: By) => void] {
  const [by, set] = useState<By>(() => (localStorage.getItem(REMEMBERED) === "text" ? "text" : "drawing"));
  return [
    by,
    (next) => {
      localStorage.setItem(REMEMBERED, next);
      set(next);
    },
  ];
}
function ShownAs(p: { by: By; onChange: (by: By) => void }) {
  return (
    <fieldset className="workflows-choice">
      <legend className="unseen">{t("Shown as")}</legend>
      <button type="button" aria-pressed={p.by === "drawing"} onClick={() => p.onChange("drawing")}>
        {t("Drawing")}
      </button>
      <button type="button" aria-pressed={p.by === "text"} onClick={() => p.onChange("text")}>
        {t("Text")}
      </button>
    </fieldset>
  );
}

const nameFor = (d: WorkflowDefinition): string => (d.on?.[0] ? sayTrigger(d.on[0]).slice(0, 200) : "");

/** What a step would be refused, with the way to let it. */
function Lacks(p: { of: WorkflowLacks[]; definition: WorkflowDefinition; onAllow?: (l: WorkflowLacks) => void }) {
  if (p.of.length === 0) return null;
  return (
    <ul className="failing notice boxed" role="status" aria-label={t("What it may not do yet")}>
      {p.of.map((l) => {
        const s = p.definition.steps?.[l.step];
        const names = { step: <bdi>{s?.name || s?.id}</bdi>, place: <Reference subject={l.place} plain /> };
        return (
          <li key={`${l.step} ${l.place}`}>
            <StatusMark mark="warn" tone="wait">
              {l.level === "write" ? rich("{step} will be refused. The workflow may not change things in {place} yet.", names) : rich("{step} will be refused. The workflow may not read {place} yet.", names)}
            </StatusMark>
            {p.onAllow ? (
              <button type="button" className="button" onClick={() => p.onAllow?.(l)}>
                {t("Let it")}
              </button>
            ) : (
              <span className="muted small">{rich("Add {place} to {list} under [may].", { place: <span className="mono">{l.place}</span>, list: <span className="mono">{l.level}</span> })}</span>
            )}
          </li>
        );
      })}
    </ul>
  );
}

/**
 * The same workflow as a drawing. The server writes each change of it into the text, so that
 * comments and order there stay. `definition` is what the text says now.
 */
function Drawn(p: { place: string; text: string; definition: WorkflowDefinition; problems: WorkflowProblem[]; onText: (text: string) => void; onBusy: (busy: boolean) => void; whole: ReactNode; lacks: WorkflowLacks[]; isNew: boolean; calm: boolean }) {
  const [drawn, setDrawn] = useState<{ definition: WorkflowDefinition; from: string }>();
  const [asked, setAsked] = useState(drawn);
  const wrote = useRef(p.text);
  useEffect(() => {
    const timer = setTimeout(() => setAsked(drawn), 250);
    return () => clearTimeout(timer);
  }, [drawn]);
  const written = useRead("workflows.rewrite", { place: p.place, text: asked?.from ?? "", definition: asked?.definition ?? p.definition }, asked !== undefined);
  const result = drawn && asked === drawn && !written.isPlaceholderData ? written.data?.text : undefined;
  useEffect(() => {
    if (result === undefined || result === wrote.current) return;
    wrote.current = result;
    p.onText(result);
  }, [result]);
  useEffect(() => () => p.onBusy(false), []);
  useEffect(() => p.onBusy(drawn !== undefined && result === undefined && !written.error), [drawn, result, written.error]);
  // The text was changed elsewhere, such as by undoing everything. The drawing begins again from it.
  useEffect(() => {
    if (p.text === wrote.current) return;
    wrote.current = p.text;
    setDrawn(undefined);
  }, [p.text]);
  const now = drawn?.definition ?? p.definition;
  const draw = (next: WorkflowDefinition) => {
    // Until someone names a new one, it is called by what starts it.
    const first = next.on?.[0];
    const named = !p.isNew || !first || (next.name && next.name !== nameFor(now));
    setDrawn({ definition: named ? next : { ...next, name: nameFor(next) }, from: drawn?.from ?? p.text });
  };
  return (
    <>
      <Lacks of={p.lacks} definition={now} onAllow={(l) => draw(allow(now, l.place, l.level))} />
      <Canvas place={p.place} definition={now} problems={p.problems} calm={p.calm} whole={p.whole} onChange={draw} />
      <RefusalText error={written.error} />
    </>
  );
}

type Writing = {
  place: string;
  text: string;
  /** Nothing was made yet, so saying what it should do is where one begins. */
  isNew?: boolean;
  /** Someone tried to save it, so what is missing is said. */
  tried?: boolean;
  onText: (text: string) => void;
  onSave: () => void;
  /** Buttons that stand beside the choice of drawing or text. `ready`: the text says what the drawing says. */
  actions: (ready: boolean) => ReactNode;
  /** What has to be seen before saving, or why saving was refused. */
  notes?: ReactNode;
  /** What is in force, whether it is on, and whether anything differs from it. */
  was?: { definition: WorkflowDefinition; on: boolean; changed: boolean } | undefined;
};

/** A workflow as a drawing or as text, with what is wrong with it and what it could do beside it. */
function Write(p: Writing) {
  const { read, checked } = useChecked(p.place, p.text);
  const [by, setBy] = useShownAs();
  const [busy, setBusy] = useState(false);
  // The last change of the drawing is written into the text before the text is shown.
  const [next, setNext] = useState<By>();
  useEffect(() => {
    if (busy || !next) return;
    setNext(undefined);
    setBy(next);
  }, [busy, next]);
  // Nobody has begun, so what is missing is no mistake yet.
  const blank = p.isNew && p.text === starters[0]?.text;
  const problems = blank ? [] : (checked?.problems ?? []);
  // While someone draws a new one, each part they have not come to yet is no mistake.
  const calm = Boolean(p.isNew && !p.tried && by === "drawing");
  const lacks = checked?.lacks ?? [];
  const could = checked && !blank && problems.length === 0 && (
    <section className="workflows-could">
      <h3>{t("Once it is on, it can")}</h3>
      <Abilities all={checked.abilities} />
      <Notes all={checked.notes} />
    </section>
  );
  return (
    <div className="write">
      {!p.isNew && (
        <details className="workflows-describe">
          <summary>{t("Say it in your own words")}</summary>
          <Describe what="workflow" place={p.place as Scope} isNew={false} text={p.text} onText={p.onText} />
        </details>
      )}
      <div className="write-bar">
        <ShownAs by={next ?? by} onChange={setNext} />
        <span role="status">{blank ? <span className="muted small">{t("Nothing here yet")}</span> : checked && (calm && problems.length > 0 ? <span className="muted small">{t("Not finished")}</span> : <Verdict problems={problems} />)}</span>
        <div className="actions">{p.actions(!busy && !blank)}</div>
      </div>
      {checked ? <RefusalText error={read.error} /> : <Loaded read={read}>{() => null}</Loaded>}
      {p.notes}
      {/* Always a line, so that the first letter that someone types moves nothing. */}
      {p.was && !(p.was.changed && checked?.definition) && <p className="workflows-saving muted">{p.was.on ? t("It is on. What you save is in force at once.") : t("What you save makes a new version.")}</p>}
      {p.was?.changed && checked?.definition && (
        <details className="workflows-saving">
          <summary>{p.was.on ? t("Saving puts this in force at once. See what changes") : t("See what changes")}</summary>
          <Changed before={p.was.definition} now={checked.definition} />
          {p.was.on && <p className="muted">{t("Runs that have started go on as they began.")}</p>}
        </details>
      )}
      {!calm && <Problems problems={problems} />}
      {by === "text" && checked?.definition && <Lacks of={lacks} definition={checked.definition} />}
      {by === "text" ? (
        <div className="write-text">
          <Editor text={p.text} place={p.place} label={t("The workflow as text")} onChange={p.onText} onSave={p.onSave} problems={problems} />
          <aside aria-label={t("What this workflow means")}>{could}</aside>
        </div>
      ) : checked?.definition ? (
        <Drawn place={p.place} text={p.text} definition={checked.definition} problems={problems.map((x) => ({ ...x, message: fromServer(x.message) }))} onText={p.onText} onBusy={setBusy} whole={could} lacks={lacks} isNew={p.isNew ?? false} calm={calm} />
      ) : (
        checked && (
          <Notice title={t("This text cannot be drawn")}>
            <p>{t("Put the mistakes in it right first.")}</p>
            <button type="button" className="button" onClick={() => setBy("text")}>
              {t("Show the text")}
            </button>
          </Notice>
        )
      )}
    </div>
  );
}

export function NewWorkflow() {
  const go = useNavigate();
  const place = useWhere() ?? "org";
  const given = (useLocation().state as { text?: string } | null)?.text;
  const teams = useAll("access.teams", {}).data?.items ?? [];
  const team = place.startsWith("team:") ? place : teams.find((x) => x.access !== "read")?.scope;
  const all = startersFor(team?.slice("team:".length) ?? "core");
  // What was given to begin with is a beginning of its own.
  const kept = useKept(`workflow new ${given ?? ""}`, given ?? starters[0]?.text ?? "");
  const { value: text, setValue: setText } = kept;
  const save = useAct("workflows.save");
  const [tried, setTried] = useState(false);
  // What someone said in the search box is what it should do.
  const [wish, setWish] = useState("");
  useCommand({ id: "form:workflows.save", name: t("New workflow"), run: (words) => setWish(words ?? "") });
  const send = () => (setTried(true), !save.isPending) && save.mutate({ place, text }, { onSuccess: (w) => (kept.sent(), void go(`/workflows/w/${w.id}/text`)) });
  return (
    <Page title={t("New workflow")} crumbs={[{ name: t("Workflows"), to: "/workflows/all" }]} actions={<ChoosePlace every={false} name={(place) => t("Belongs to {place}", { place })} />} wide>
      {kept.back && <HereAgain onStartOver={kept.startOver} />}
      <Describe key={wish} wish={wish} quiet what="workflow" place={place as Scope} isNew={all.some((s) => s.text === text)} text={text} onText={setText} />
      <div className="starters" role="group" aria-label={t("Start from")}>
        <span className="muted" aria-hidden="true">
          {t("Start from")}
        </span>
        {all.map((s) => (
          <button key={s.name} type="button" className="starter" aria-pressed={text === s.text} title={s.about} onClick={() => setText(s.text)}>
            {s.name}
          </button>
        ))}
        <Link to="/agents/ready">{t("Ready-made, with agents")}</Link>
      </div>
      <Write
        isNew
        tried={tried}
        place={place}
        text={text}
        onText={setText}
        onSave={send}
        notes={<RefusalText error={save.error} />}
        actions={(ready) => (
          <>
            <span className="muted small">{t("It does nothing until you turn it on.")}</span>
            <button type="button" className="button primary" disabled={!ready} aria-busy={save.isPending} onClick={send}>
              <Save aria-hidden="true" />
              {t("Save workflow")}
            </button>
          </>
        )}
      />
    </Page>
  );
}

function Text(p: { detail: Detail }) {
  const { workflow: w, version, at } = p.detail;
  const kept = useKept(`workflow ${w.id}`, { text: version.text, base: { text: version.text, at } }, (now) => now.text !== now.base.text);
  const { text, base } = kept.value;
  const setText = (text: string) => kept.setValue((now) => ({ ...now, text }));
  const setBase = (base: { text: string; at: number }) => kept.setValue((now) => ({ ...now, base }));
  const [by, setBy] = useShownAs();
  const save = useAct("workflows.save", () => ({ expect: { subject: `workflow:${w.id}`, version: base.at } }));
  const changed = text !== base.text;
  // Someone else saved, or one's own save is known here before its answer. Without a difference there is
  // nothing to decide.
  useEffect(() => {
    if (version.text !== base.text && (!changed || version.text === text)) {
      setText(version.text);
      setBase({ text: version.text, at });
    } else if (version.text === base.text && at !== base.at) setBase({ text: base.text, at });
  }, [version.text, at, changed, base, text]);
  if (w.path)
    return (
      <>
        <p className="muted">
          {rich("It is kept in {path}. Change it there, through a pull request.", { path: <span className="mono">{w.path}</span> })}
        </p>
        <ShownAs by={by} onChange={setBy} />
        {by === "text" ? <Editor text={version.text} place={w.place} label={t("The workflow as text")} /> : <Canvas place={w.place} definition={version.definition} />}
      </>
    );
  const theirs = version.text !== base.text && version.text !== text && !save.isPending;
  const send = () => {
    if (save.isPending || !changed) return;
    save.mutate(
      { workflow: w.id, text },
      {
        onSuccess: (saved) => {
          // One that waits is among the versions, and what is in force stays here.
          if (saved.waits) setText(version.text);
          else setBase({ text, at });
          if (saved.waits) return toast({ text: t("Saved as version {n}. It waits to be accepted.", { n: saved.waits.version }) });
          const before = version.text;
          toast({
            text: w.status === "on" ? t("Version {n} is in force. Runs that have started go on as they began.", { n: saved.version }) : t("Saved as version {n}", { n: saved.version }),
            undo: () => save.mutate({ workflow: w.id, text: before }, { onSuccess: (x) => toast({ text: t("Version {old} is in force again, as version {n}", { old: version.number, n: x.version }) }) }),
          });
        },
      },
    );
  };
  return (
    <>
    {kept.back && changed && <HereAgain onStartOver={kept.startOver} />}
    <Write
      place={w.place}
      text={text}
      onText={setText}
      onSave={send}
      was={{ definition: version.definition, on: w.status === "on" && !w.reviewed, changed }}
      notes={
        theirs ? (
          <div className="notice boxed" role="alert">
            <strong>{t("Someone else saved another version")}</strong>
            <p>{t("Your text is kept here and not saved.")}</p>
            <div className="actions">
              <button type="button" className="button" onClick={() => setBase({ text: version.text, at })}>
                {t("Go on with mine")}
              </button>
              <button
                type="button"
                className="button"
                onClick={() => {
                  setText(version.text);
                  setBase({ text: version.text, at });
                }}
              >
                {t("Take theirs")}
              </button>
            </div>
          </div>
        ) : (
          <RefusalText error={save.error} />
        )
      }
      actions={(ready) => (
        <>
          {changed && !theirs && (
            <button type="button" className="button quiet" onClick={() => setText(base.text)}>
              {t("Undo all changes")}
            </button>
          )}
          <Link className="button" to={`/workflows/w/${w.id}/test`} state={{ text }}>
            <FlaskConical aria-hidden="true" />
            {t("Test this")}
          </Link>
          <button type="button" className="button primary" disabled={!changed || theirs || !ready} aria-busy={save.isPending} onClick={send}>
            <Save aria-hidden="true" />
            {t("Save workflow")}
          </button>
        </>
      )}
    />
    </>
  );
}

function Versions(p: { detail: Detail }) {
  const { workflow: w } = p.detail;
  const lines = useAll("workflows.versions", { workflow: w.id });
  const [chosen, setChosen] = useState<number>();
  const all = [...(lines.data?.items ?? [])].reverse();
  const shown = chosen ?? all[0]?.number ?? w.version;
  const now = useRead("workflows.get", { workflow: w.id, version: shown });
  const before = useRead("workflows.get", { workflow: w.id, version: shown - 1 }, shown > 1);
  const save = useAct("workflows.save");
  return (
    <Loaded read={lines}>
      {() => (
        <div className="workflows-versions">
          <ol aria-label={t("Versions")}>
            {all.map((v) => (
              <li key={v.number}>
                <button type="button" aria-pressed={v.number === shown} onClick={() => setChosen(v.number)}>
                  <strong className="tabular">{t("Version {n}", { n: v.number })}</strong>
                  {v.number === w.version && <Tag tone="active">{t("In force")}</Tag>}
                  <span className="muted small">
                    <By of={v.by} /> <Time at={v.at} />
                  </span>
                </button>
              </li>
            ))}
          </ol>
          <Loaded read={now}>
            {(d) => (
              <div className="version">
                <header>
                  <p className="muted small">{shown > 1 ? t("What version {n} changed", { n: shown }) : t("The first version")}</p>
                  {!w.path && shown !== w.version && (
                    <button
                      type="button"
                      className="button"
                      aria-busy={save.isPending}
                      onClick={() => save.mutate({ workflow: w.id, text: d.version.text }, { onSuccess: (x) => toast({ text: t("Version {old} is in force again, as version {n}", { old: shown, n: x.version }) }) })}
                    >
                      {t("Restore this version")}
                    </button>
                  )}
                </header>
                <RefusalText error={save.error} />
                {before.data && shown > 1 && <Changed before={before.data.version.definition} now={d.version.definition} />}
                <div className="workflows-drawn">
                  <Canvas key={shown} place={w.place} definition={d.version.definition} />
                </div>
                <details>
                  <summary>{shown > 1 ? t("The same as text, with what changed in it") : t("The same as text")}</summary>
                {(shown === 1 || before.data) && (
                  <Editor key={shown} text={d.version.text} place={w.place} label={t("Version {n}", { n: shown })} {...(shown > 1 && before.data ? { before: before.data.version.text } : {})} />
                )}
                </details>
              </div>
            )}
          </Loaded>
        </div>
      )}
    </Loaded>
  );
}

const reasons: Record<NotStartedReason, string> = {
  condition: t("A condition did not hold"),
  paused: t("The workflow was paused"),
  overlap: t("Another run was active"),
  too_many: t("Too many runs in the hour"),
  loop: t("It would have gone in a circle"),
  access: t("No access"),
  broken: t("It could not be worked out"),
  emergency: t("An emergency stop was in force"),
};

function OneConsidered(p: { event: ConsideredEvent }) {
  const go = useNavigate();
  const { outcome, replayed, at, id } = p.event;
  const event = p.event.event as { kind: string; subject?: string };
  const run = "started" in outcome ? outcome.started.run : replayed;
  return (
    <li>
      <div className="considered">
        <span>{sayEvent(event.kind)}</span>
        {event.subject && <Reference subject={event.subject} plain />}
        <span className="muted small">
          <Time at={at} />
        </span>
      </div>
      <div className="considered">
        {run ? (
          <Reference subject={`run:${run}`} />
        ) : (
          "not" in outcome && (
            <>
              <StatusMark mark="empty">{reasons[outcome.not.reason]}</StatusMark>
              <span className="small">{sayWhy(outcome.not.why) ?? fromServer(outcome.not.why)}</span>
              {outcome.not.reason === "loop" && p.event.from && <PlainLink to={`/workflows/run/${p.event.from}`}>{t("Show the whole chain")}</PlainLink>}
            </>
          )
        )}
        {!run && <Act op="workflows.replay" input={{ considered: id }} label={t("Start it now")} onDone={(r) => void go(`/workflows/run/${r.id}`)} />}
        <Link className="button quiet" to={`/workflows/w/${p.event.workflow}/test?event=${id}`}>
          {t("Test with this")}
        </Link>
      </div>
    </li>
  );
}
function Considered(p: { workflow: string; missed: number }) {
  const [after, setAfter] = useState<(string | undefined)[]>([undefined]);
  const [missed, setMissed] = useState(false);
  return (
    <>
      {p.missed > 0 && (
        <fieldset className="workflows-choice">
          <legend className="unseen">{t("Which events")}</legend>
          {[false, true].map((m) => (
            <button key={String(m)} type="button" aria-pressed={missed === m} onClick={() => setMissed(m)}>
              {m ? t("Missed while paused, {n}", { n: p.missed }) : t("All")}
            </button>
          ))}
        </fieldset>
      )}
      <ol className="considered-list">
        {after.map((a, i) => (
          <ConsideredPage key={a ?? "first"} workflow={p.workflow} missed={missed} after={a} {...(i === after.length - 1 ? { onMore: (n: string) => setAfter([...after, n]) } : {})} />
        ))}
      </ol>
    </>
  );
}
function ConsideredPage(p: { workflow: string; missed: boolean; after: string | undefined; onMore?: (next: string) => void }) {
  const read = useRead("workflows.history", { workflow: p.workflow, missed: p.missed, ...(p.after ? { after: p.after } : {}) });
  return (
    <Loaded read={read}>
      {(r) => (
        <>
          {r.items.map((e) => (
            <OneConsidered key={e.id} event={e} />
          ))}
          {r.items.length === 0 && !p.after && (
            <li>
              <Notice title={t("Nothing to consider yet")}>
                <p>{t("Every event it listens to appears here, with the run it started or the reason it did not.")}</p>
              </Notice>
            </li>
          )}
          {p.onMore && r.next && (
            <li>
              <More next={r.next} busy={read.isFetching} onMore={() => r.next && p.onMore?.(r.next)} />
            </li>
          )}
        </>
      )}
    </Loaded>
  );
}

/** Starts it by hand. If it asks for something, that is asked first. */
function StartByHand(p: { detail: Detail }) {
  const go = useNavigate();
  const { workflow: w, version } = p.detail;
  const inputs = version.definition.inputs ?? [];
  const open = (r: { id: string }) => void go(`/workflows/run/${r.id}`);
  if (inputs.length === 0) return <Act op="workflows.start" input={{ workflow: w.id }} icon={Play} primary onDone={open} />;
  return (
    <FormButton op="workflows.start" primary icon={<Play aria-hidden="true" />} input={(form) => ({ workflow: w.id, inputs: inputsOf(inputs, form) })} onDone={open}>
      {inputs.map((i, n) => (
        <InputField key={i.name} input={i} autoFocus={n === 0} />
      ))}
    </FormButton>
  );
}

function Actions(p: { detail: Detail }) {
  const { workflow: w, version, abilities, notes, at } = p.detail;
  const expect = { subject: `workflow:${w.id}`, version: at };
  if (w.status === "removed") return null;
  const byHand = version.definition.on?.some((x) => x.by_hand);
  return (
    <>
      {w.status === "on" && byHand && <StartByHand detail={p.detail} />}
      {w.status !== "on" && (
        <FormButton op="workflows.turn_on" primary editing={expect} input={() => ({ workflow: w.id })}>
          <p>{t("From then on, it does these things by itself:")}</p>
          <Abilities all={abilities} />
          <Notes all={notes} />
          {w.status === "draft" && <p className="muted small">{t("You will be accountable for it, and it can do no more than you can.")}</p>}
        </FormButton>
      )}
    </>
  );
}
function MoreActions(p: { detail: Detail }) {
  const { workflow: w } = p.detail;
  const go = useNavigate();
  const me = useRead("access.me", {}).data?.id;
  if (w.status === "removed") return null;
  return (
    <>
      {(w.status === "on" || (w.held && !w.paused_by)) && <Act op="workflows.pause" input={{ workflow: w.id }} undo={() => ({ op: "workflows.turn_on", input: { workflow: w.id } })} />}
      {me && me !== w.owner && <Act op="workflows.take_over" input={{ workflow: w.id }} />}
      {!w.path && w.status !== "draft" && !w.waits && (
        <Act op="workflows.review" input={{ workflow: w.id, needed: !w.reviewed }} label={w.reviewed ? t("Stop asking for a second person") : t("Ask for a second person")} />
      )}
      {!w.path && <Act op="workflows.remove" input={{ workflow: w.id }} onDone={() => void go("/workflows/all")} />}
    </>
  );
}

/** A change that waits for others: because of who made it, or because every change needs a second person (WF-5, CODE-18). */
function WaitsForOthers(p: { workflow: Detail["workflow"]; waits: NonNullable<Detail["workflow"]["waits"]> }) {
  const { version, by, accepted = [] } = p.waits;
  const w = p.workflow;
  const me = useRead("access.me", {}).data?.id;
  const input = { workflow: w.id, version };
  return (
    <div className="notice boxed" role="status">
      <strong>{t("Version {n} waits to be accepted", { n: version })}</strong>
      <p>
        {rich("{who} changed this workflow. Version {n} stays in force until a person who manages it accepts the change.", { who: <By of={by} />, n: w.version })}
      </p>
      <Reasons waits={p.waits} />
      <div className="actions">
        {!(w.reviewed && me === by.member) && !(me && accepted.includes(me)) && <Act op="workflows.accept" input={input} />}
        <Act op="workflows.decline" input={input} />
        <Link className="button quiet" to={`/workflows/w/${w.id}/versions`}>
          {t("See what changed")}
        </Link>
      </div>
    </div>
  );
}

/** Why a change waits, what it still needs, and who accepted it so far. */
function Reasons(p: { waits: Pick<NonNullable<Detail["workflow"]["waits"]>, "widens" | "beyond" | "outside" | "accepted"> }) {
  const { widens, beyond = [], outside = false, accepted = [] } = p.waits;
  return (
    <>
      {outside && <p>{t("The run that changed it had read something from outside that nobody accepted. Look closely at what it says now.")}</p>}
      {beyond.length > 0 && (
        <>
          <p>{accepted.length > 0 ? t("Nobody who accepted it so far may do this themselves, so it needs someone who may:") : t("Whoever changed it may not do this themselves, and the workflow would do it for them:")}</p>
          <Abilities all={beyond} />
        </>
      )}
      {accepted.length > 0 && (
        <p className="muted">
          {t("Accepted so far by:")} <Members ids={accepted} />
        </p>
      )}
      {widens.length > 0 && (
        <>
          <p>{t("It would do more than before:")}</p>
          <Abilities all={widens} />
        </>
      )}
    </>
  );
}

function Members(p: { ids: string[] }) {
  return (
    <span className="workflows-members">
      {p.ids.map((id) => (
        <Who key={id} id={id} />
      ))}
    </span>
  );
}

/** Who made it what it is, where that limits it, and how a person ends that (CODE-18). */
function MadeBy(p: { detail: Detail }) {
  const { workflow: w, version, abilities } = p.detail;
  const { agents, held_back, beyond_you } = p.detail.authors;
  if (w.status === "draft" || (agents.length === 0 && held_back.length === 0)) return null;
  return (
    <div className="notice boxed" role="status">
      {agents.length > 0 ? (
        <>
          <strong>{t("Agents had a part in this, and no person has accepted it since")}</strong>
          <p>
            <Members ids={agents} />
          </p>
          <p>{w.held ? t("It is paused, because one of them is paused or gone. It goes on when that agent can work again, or when you accept it.") : t("It can do no more than each of them may, and pauses when one of them does.")}</p>
        </>
      ) : (
        <strong>{t("It cannot do everything that its text allows")}</strong>
      )}
      {held_back.length > 0 && (
        <>
          <p>{t("Its text allows this, but not everyone who changed it could do it then, so it does not happen:")}</p>
          <Abilities all={held_back} />
        </>
      )}
      <div className="actions">
        <FormButton op="workflows.accept" label={t("Accept as it stands")} input={() => ({ workflow: w.id, version: version.number })}>
          <p>{t("You agree with all of its text as it is now. From then on it can do this, as far as you may do it yourself at this moment:")}</p>
          <Abilities all={abilities.filter((a) => !beyond_you.includes(a))} />
          {beyond_you.length > 0 && (
            <>
              <p>{t("It still cannot do this, because you may not:")}</p>
              <Abilities all={beyond_you} />
            </>
          )}
        </FormButton>
      </div>
    </div>
  );
}

/** A change in the code that waits, because it could do more than before (CODE-18). */
function Waits(p: { workflow: Detail["workflow"] }) {
  const w = p.workflow;
  const me = useRead("access.me", {}).data?.id;
  const repo = w.place.startsWith("repo:") ? w.place.slice("repo:".length) : "";
  const files = useRead("workflows.in_code", { repo }, Boolean(repo && w.path)).data?.files;
  const file = files?.find((f) => f.workflow === w.id);
  if (w.waits) return <WaitsForOthers workflow={w} waits={w.waits} />;
  if (!file?.waits && !file?.problem) return null;
  return (
    <div className="notice boxed" role="status">
      {file.problem && (
        <>
          <strong>{t("The text on the default branch cannot be used")}</strong>
          <p>{fromServer(file.problem)}</p>
          <p className="muted">{t("The version before it stays in force.")}</p>
        </>
      )}
      {file.waits && (
        <>
          <strong>{file.waits.widens.length > 0 ? t("Version {n} would do more than before", { n: file.waits.version }) : t("Version {n} waits to be accepted", { n: file.waits.version })}</strong>
          <p>
            {rich("{who} brought it to the default branch. Until someone who manages the repository accepts it, the version before it runs.", { who: <By of={file.waits.by} /> })}
          </p>
          <Reasons waits={file.waits} />
          {!(me && file.waits.accepted?.includes(me)) && <Act op="workflows.accept" input={{ workflow: w.id, version: file.waits.version }} />}
        </>
      )}
    </div>
  );
}

function Budget(p: { workflow: string; run: number | null | undefined }) {
  const budget = useRead("budgets.get", { budget: `workflow:${p.workflow}` }).data?.budget;
  return (
    <Side title={t("Budget")}>
      {budget ? <Money money={budget} /> : <p className="muted">{t("No limit of its own. One run can cost {amount} at most.", { amount: number(p.run ?? 5, { style: "currency", currency: "USD" }) })}</p>}
      <FormButton op="budgets.set" editing={budget ? `budget:${budget.id}` : undefined} input={(form) => ({ budget: `workflow:${p.workflow}`, dollars: Number(form.get("dollars")), days: Number(form.get("days")) || 30 })}>
        <TextField name="dollars" label={t("Dollars")} type="number" required autoFocus {...(budget ? { defaultValue: String(budget.limit / 1e6) } : {})} />
        <TextField name="days" label={t("Days until it starts again from nothing")} type="number" required defaultValue={String((budget?.period ?? 30 * 86_400_000) / 86_400_000)} />
      </FormButton>
    </Side>
  );
}

const startsWith = (d: WorkflowDefinition): string => list((d.on ?? []).map(sayTrigger));

export function OneWorkflow() {
  const { id = "", tab = "runs" } = useParams();
  const read = useRead("workflows.get", { workflow: id });
  return (
    <Loaded read={read}>
      {(d) => {
        const { workflow: w, version, abilities, next_at } = d;
        const to = `/workflows/w/${w.id}`;
        const tabs = [
          { to, name: t("Runs") },
          { to: `${to}/text`, name: t("Steps") },
          { to: `${to}/test`, name: t("Test"), rare: true },
          { to: `${to}/versions`, name: t("Versions"), rare: true },
          { to: `/agents/workflow/${w.id}`, name: t("What came of it"), rare: true },
          { to: `${to}/events`, name: t("Why it started or not"), ...(w.missed > 0 ? { count: w.missed } : { rare: true }) },
        ];
        const facts: [string, ReactNode][] = [
          [t("Accountable"), <Who key="o" id={w.owner} />],
          [t("Where"), <PlaceName key="p" scope={w.place} />],
          [t("Version"), number(w.version)],
          ...(w.reviewed ? [[t("Changes"), t("Need a second person")] as [string, ReactNode]] : []),
          ...(next_at ? [[t("Next start"), <Time key="n" at={next_at} />] as [string, ReactNode]] : []),
        ];
        return (
          <ObjectPage
            key={w.id}
            subject={`workflow:${w.id}`}
            title={w.name}
            crumbs={[{ name: t("Workflows"), to: "/workflows/all" }]}
            status={<WorkflowMark status={w.status} />}
            facts={w.about && <bdi>{w.about}</bdi>}
            actions={<Actions detail={d} />}
            more={<MoreActions detail={d} />}
            tabs={<Tabs label={t("About this workflow")} at={tab === "runs" ? to : `${to}/${tab}`} tabs={tabs} />}
            side={
              tab !== "text" && (
                <>
                  <Side title={t("About this workflow")}>
                    <Facts facts={facts} />
                  </Side>
                  <Side title={t("What it does")}>
                    <Abilities all={abilities} />
                    {w.shared && w.status !== "removed" && <PlainLink to={`/workflows/component/${w.id}`}>{t("How others use it")}</PlainLink>}
                  </Side>
                  {(version.definition.may?.prove?.length ?? 0) > 0 && w.status !== "removed" && <Trust workflow={w.id} services={version.definition.may?.prove ?? []} />}
                  <Budget workflow={w.id} run={version.definition.limits?.dollars} />
                  <Questions by={`workflow:${w.id}`} />
                </>
              )
            }
          >
            <WorkflowCostsMore of={`workflow:${w.id}`} />
            <Waits workflow={w} />
            {w.status === "paused" && w.paused_by && (
              <p className="notice boxed">
                <span>{t("Paused by hand")}</span> <By of={w.paused_by} />
                <span className="muted">{t("It starts nothing until someone turns it on again.")}</span>
              </p>
            )}
            {version.number === w.version && <MadeBy detail={d} />}
            <Failing workflow={w.id} version={w.version} steps={version.definition.steps} />
            <NewerParts of={version.definition} />
            {tab === "text" ? (
              <Text detail={d} />
            ) : tab === "test" ? (
              <TryIt detail={d} />
            ) : tab === "versions" ? (
              <Versions detail={d} />
            ) : tab === "events" ? (
              <Considered workflow={w.id} missed={w.missed} />
            ) : (
              <RunPages
                workflow={w.id}
                name={w.name}
                empty={
                  <Notice title={t("It has not run yet")}>
                    <p>{(version.definition.on ?? []).length === 0 ? t("Nothing starts it yet.") : w.status === "on" ? t("It starts with: {what}", { what: startsWith(version.definition) }) : t("Turn it on, and it starts with: {what}", { what: startsWith(version.definition) })}</p>
                  </Notice>
                }
              />
            )}
          </ObjectPage>
        );
      }}
    </Loaded>
  );
}
