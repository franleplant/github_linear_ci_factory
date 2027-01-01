// How a run went, wherever one is shown. "Succeeded" says that nothing broke. Whether the work was done
// is for the agents in it to say, and whether that can be relied on is for flags (FAC-11, FAC-30).
import { useEach } from "../api/client";
import type { AgentOutcome, Run, RunFlags, RunState } from "../api/ops.gen";
import { t } from "../text";
import { Said } from "./said";
import { type Mark, StatusMark, type Tone } from "./status";
import { Reference } from "./things";

type Look = { mark: Mark; name: string; tone?: Tone };
export const runStates: Record<RunState, Look> = {
  queued: { mark: "dashed", name: t("In line"), tone: "wait" },
  running: { mark: "half", name: t("Running"), tone: "active" },
  waiting: { mark: "paused", name: t("Waiting"), tone: "wait" },
  paused: { mark: "paused", name: t("Paused"), tone: "wait" },
  cancelling: { mark: "half", name: t("Cleaning up"), tone: "active" },
  succeeded: { mark: "done", name: t("Succeeded"), tone: "good" },
  failed: { mark: "failed", name: t("Failed"), tone: "bad" },
  cancelled: { mark: "crossed", name: t("Cancelled") },
};
const partly: Look = { mark: "half", name: t("Partly done"), tone: "wait" };

/** The most that the server answers about at a time. */
const MOST = 100;
type Went = { id: string; state: RunState; partly?: boolean };
/** The flags on each of these runs. Only one that succeeded can look better than it is. */
export function useRunFlags(runs: Went[]): Map<string, RunFlags> {
  // Always in one order, so that runs which only change places are not asked about again.
  const asked = [...new Set(runs.filter((r) => r.state === "succeeded").map((r) => r.id))].sort();
  const parts = Array.from({ length: Math.ceil(asked.length / MOST) }, (_, n) => ({ runs: asked.slice(n * MOST, (n + 1) * MOST) }));
  return new Map(useEach("flags.on_runs", parts).flatMap((x) => x.items).map((x) => [x.run, x]));
}
function lookOf(run: Went, flags: RunFlags | undefined): Look {
  if (run.state !== "succeeded") return runStates[run.state];
  if (flags && flags.problems > 0) return { mark: "failed", tone: "bad", name: t("A problem") };
  if (flags && flags.open > 0) return { mark: "warn", tone: "wait", name: t("Worth a look") };
  return run.partly ? partly : runStates.succeeded;
}
/** In a list, what `useRunFlags` found for all of it is passed on, so that each does not ask by itself. */
export function RunMark(p: { run: Pick<Run, "id" | "state" | "partly">; flags?: Map<string, RunFlags> }) {
  const own = useRunFlags(p.flags ? [] : [p.run]);
  const { mark, tone, name } = lookOf(p.run, (p.flags ?? own).get(p.run.id));
  return (
    <StatusMark mark={mark} {...(tone ? { tone } : {})}>
      {name}
    </StatusMark>
  );
}

/** For a step in which an agent did only a part of what it was asked. */
export const PartlyMark = () => (
  <StatusMark mark={partly.mark} tone="wait">
    {partly.name}
  </StatusMark>
);

const outcomes: Record<AgentOutcome["outcome"], Look> = {
  done: { mark: "done", tone: "good", name: t("Done") },
  partly,
  failed: { mark: "failed", tone: "bad", name: t("Not done") },
};
/** What an agent gave back at the end of its step, if that is what this is. */
export function outcomeIn(output: unknown): AgentOutcome | undefined {
  const o = output as Partial<AgentOutcome> | null;
  return o && typeof o === "object" && typeof o.summary === "string" && o.outcome !== undefined && o.outcome in outcomes ? (o as AgentOutcome) : undefined;
}
/** How it went, in the agent's own words (FAC-11). It says so itself, so it is no proof.
 *  `heading` is one level below the heading it stands under. */
export function OutcomeOf(p: { outcome: AgentOutcome; unsure?: boolean; heading?: "h3" | "h4" }) {
  const Heading = p.heading ?? "h4";
  const o = p.outcome;
  const said = outcomes[o.outcome];
  // What it says it did is not shown as good while someone still has to look whether it is so.
  const { mark, tone, name }: Look = p.unsure ? { ...(said.tone === "good" ? { mark: "empty" } : said), name: t("It says: {outcome}", { outcome: said.name }) } : said;
  const lists: [string, string[] | undefined][] = [
    [t("Look at this"), o.attention],
    [t("Not done"), o.not_done],
    [t("It took this for granted"), o.assumed],
    [t("Settled since it last worked on this"), o.settled ?? []],
  ];
  return (
    <div className="outcome">
      <StatusMark mark={mark} {...(tone ? { tone } : {})}>
        {name}
      </StatusMark>
      <Said text={o.summary} />
      {o.produced && o.produced.length > 0 && (
        <p className="produced">
          <span className="muted">{t("Made:")}</span>
          {o.produced.map((x) => (/^\w+:[\w/.-]+$/.test(x) ? <Reference key={x} subject={x} /> : <span key={x}>{x}</span>))}
        </p>
      )}
      {o.unproven && o.unproven.length > 0 && (
        <div>
          <Heading>{t("Nothing shows this, and it did not say why")}</Heading>
          <ul>
            {o.unproven.map((u) => (
              <li key={`${u.on} ${u.claim}`}>
                <Reference subject={u.on} /> {u.claim ? t("claim {id}", { id: u.claim }) : t("how it looks before and after")}
              </li>
            ))}
          </ul>
        </div>
      )}
      {lists.map(
        ([title, all]) =>
          all &&
          all.length > 0 && (
            <div key={title}>
              <Heading>{title}</Heading>
              <ul>
                {all.map((x) => (
                  <li key={x}>
                    <Said text={x} />
                  </li>
                ))}
              </ul>
            </div>
          ),
      )}
    </div>
  );
}
