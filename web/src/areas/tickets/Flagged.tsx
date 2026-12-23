// Tickets that are about to miss a target of the team, or already did (PLAN-12).
import type { ReactNode } from "react";
import { useRead } from "../../api/client";
import type { Promised, Watch } from "../../api/ops.gen";
import { rich, t } from "../../text";
import { Reference, StatusMark, Time } from "../../ui";

const wanted: Record<Promised, string> = { answer: t("Answer"), resolve: t("Finish"), review: t("Review") };

function Due(p: { at: number; late: boolean }) {
  const when = <Time key="when" at={p.at} />;
  return <>{p.late ? rich("was due {when}", { when }) : rich("due {when}", { when })}</>;
}

export function Flagged(p: { team: string }) {
  const all = useRead("tickets.flagged", { team: p.team }).data ?? [];
  if (all.length === 0) return null;
  return (
    <section className="grouped flagged" aria-label={t("Needs someone now")}>
      <header>
        <h2>{t("Needs someone now")}</h2>
      </header>
      <ul className="plain">
        {all.map((f) => (
          <li key={`${f.ticket.id}:${f.promise}:${f.target}`}>
            <Reference subject={`ticket:${f.ticket.id}`} />
            <StatusMark mark={f.late ? "crossed" : "half"} tone={f.late ? "bad" : "wait"}>
              {wanted[f.promise]}{" "}
              <Due at={f.due} late={f.late} />
            </StatusMark>
            <span className="muted small">{f.promise === "review" ? <Reference subject={`pull:${f.target}`} plain /> : <bdi>{f.target}</bdi>}</span>
          </li>
        ))}
      </ul>
    </section>
  );
}

/** What was promised about a ticket, for the side of its page. */
export function promiseFacts(all: Watch[]): [string, ReactNode][] {
  return all
    .filter((w) => w.promise !== "review" || w.flagged)
    .map((w) => [
      wanted[w.promise],
      w.kept ? (
        <StatusMark key={w.target} mark={w.missed ? "crossed" : "done"} tone={w.missed ? "bad" : "good"}>
          {w.missed ? t("Late") : t("In time")}
        </StatusMark>
      ) : (
        <StatusMark key={w.target} mark={w.missed ? "crossed" : w.flagged ? "half" : "empty"} {...(w.missed ? { tone: "bad" as const } : w.flagged ? { tone: "wait" as const } : {})}>
          <Due at={w.due} late={Boolean(w.missed)} />
        </StatusMark>
      ),
    ]);
}
