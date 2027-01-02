// What came of the latest work of one agent, and what all of it came to: the first question of whoever
// opens its page. What it did step by step is under Activity.
import { Link } from "react-router";
import type { RosterBecame, RosterDid, Rostered } from "../../api/ops.gen";
import { useRead } from "../../api/client";
import { t } from "../../text";
import { type Mark, Row, Rows, RunMark, StatusMark, Time, type Tone, useKind, useRunFlags } from "../../ui";
import { dollars } from "./parts";
import { resultsOf } from "./Roster";

const marks: Record<RosterBecame, [string, Mark, Tone?]> = {
  open: [t("Open"), "half", "active"],
  merged: [t("Merged"), "done", "good"],
  reverted: [t("Taken back"), "warn", "bad"],
  dropped: [t("Closed"), "crossed"],
  done: [t("Done"), "done", "good"],
  partly: [t("Partly done"), "half", "wait"],
  failed: [t("Not done"), "failed", "bad"],
  stopped: [t("Stopped"), "crossed"],
  left: [t("Left unfinished"), "half", "wait"],
};

function One(p: { did: RosterDid; flags: ReturnType<typeof useRunFlags> }) {
  const { did } = p;
  const { kind, id } = useKind(did.about);
  const [name, mark, tone]: [string, Mark, Tone?] = did.undone_in ? [t("To be taken back"), "warn", "bad"] : did.brought ? [t("Brought a fault"), "warn", "bad"] : marks[did.became];
  // What an agent says about a task is not shown as good while a person still has to look at it.
  const said = did.about.startsWith("run:") && (did.became === "done" || did.became === "partly");
  return (
    <Row
      {...(kind && { to: kind.to(id) })}
      title={did.title}
      meta={did.said && <span dir="auto">{did.said}</span>}
      status={
        <>
          {did.cost != null && <span className="small muted tabular">{dollars(did.cost)}</span>}
          {said && (p.flags.get(id)?.open || p.flags.get(id)?.problems) ? (
            <RunMark run={{ id, state: "succeeded" }} flags={p.flags} />
          ) : (
            <StatusMark mark={mark} {...(tone && { tone })}>
              {name}
            </StatusMark>
          )}
          <span className="small muted">
            <Time at={did.at} style="age" />
          </span>
        </>
      }
    />
  );
}

/** What all of it came to, in one line. */
export function Tally(p: { of: Rostered }) {
  const { cost } = p.of;
  const said = [resultsOf([p.of]), cost != null && cost > 0 && t("{amount} spent", { amount: dollars(cost) })].filter(Boolean).join(" · ");
  return said ? <p className="muted">{t("In the last 28 days: {what}", { what: said })}</p> : null;
}

export function Lately(p: { of: Rostered }) {
  const open = (useRead("home.agents", { agent: p.of.member.id }).data?.agents ?? []).flatMap((a) => a.work);
  // What it still works on is said above already, under its ticket or its pull request.
  const all = (p.of.lately ?? []).filter((d) => (d.became !== "open" && d.became !== "left") || !open.some((w) => w.about === d.about || w.title === d.title));
  const flags = useRunFlags(all.filter((d) => d.about.startsWith("run:")).map((d) => ({ id: d.about.slice(4), state: "succeeded" as const })));
  if (all.length === 0 && open.length > 0) return <p className="muted">{t("Nothing is finished yet.")}</p>;
  if (all.length === 0) return <p className="muted">{t("No work of it that you can see is on record in the last 28 days.")}</p>;
  return (
    <Rows label={t("What came of its work")}>
      {all.map((d, i) => (
        <One key={`${d.about} ${i}`} did={d} flags={flags} />
      ))}
    </Rows>
  );
}
/** Everything that it did, step by step. */
export const AllOfIt = (p: { agent: string }) => <Link to={`/activity/by/${p.agent}`}>{t("Everything it did")}</Link>;
