// Whether a goal is reached, once every ticket of it is closed (PLAN-6, PLAN-8). Closed tickets do not say so by
// themselves: what was cancelled, left or only guessed stands here, and a person decides.
import type { ReactNode } from "react";
import { Link } from "react-router";
import type { GoalOutcome, Ops, RestsOn } from "../../api/ops.gen";
import { number, plural, t } from "../../text";
import { Act, By, InBrief, Section, Time } from "../../ui";
import { isOver } from "./state";

type Came = GoalOutcome["finished"][number];
const doubts: Partial<Record<RestsOn, string>> = {
  shaken: t("Built on something that was opened again"),
  left: t("Something is left"),
  unproven: t("Without the evidence it needs"),
  guess: t("Rests on a guess"),
};
/** So many stand there at once. More wait behind their number, so that the question stays in view. */
const AT_ONCE = 6;

function Line(p: { ticket: Came["ticket"]; words: string; why?: ReactNode; again?: boolean }) {
  const { ticket: x } = p;
  return (
    <li>
      <div className="came-to-words">
        <span className="came-to-name">
          <Link className="link" to={`/tickets/t/${x.id}`}>
            <bdi>{x.title}</bdi>
          </Link>
          {p.why && <span className="muted">{p.why}</span>}
        </span>
        {p.words && <InBrief text={p.words} />}
      </div>
      {p.again && <Act op="tickets.reopen" of={x.title} label={t("Open again")} input={{ ticket: x.id }} />}
    </li>
  );
}
const wordsOf = (x: Came): string => {
  const own = x.rests_on === "left" ? x.left : x.rests_on === "guess" ? x.assumed : [];
  return !own?.length ? (x.found ?? "") : own.length === 1 ? own[0]! : own.map((w) => `- ${w}`).join("\n");
};
function Folded(p: { title: string; all: Came[] }) {
  if (p.all.length === 0) return null;
  return (
    <Section title={p.title} folded note={number(p.all.length)}>
      <ul className="came-to" aria-label={p.title}>
        {p.all.map((f) => (
          <Line key={f.ticket.id} ticket={f.ticket} words={wordsOf(f)} />
        ))}
      </ul>
    </Section>
  );
}

export function Reached(p: { detail: Ops["projects.get"]["output"]; add: ReactNode }) {
  const { outcome: o, project: x } = p.detail;
  if (!o) return null;
  const { settled } = o;
  const gone = x.state === "cancelled";
  const again = !isOver(x);
  const doubtful = o.finished.filter((f) => doubts[f.rests_on]);
  const many = o.cancelled.length + doubtful.length;
  const title = t("Cancelled, left or guessed");
  const against = (
    <ul className="came-to" aria-label={title}>
      {o.cancelled.map((c) => (
        <Line key={c.ticket.id} ticket={c.ticket} words={c.why ?? ""} why={t("Cancelled")} again={again} />
      ))}
      {doubtful.map((f) => (
        <Line key={f.ticket.id} ticket={f.ticket} words={wordsOf(f)} why={doubts[f.rests_on]} again={again} />
      ))}
    </ul>
  );
  return (
    <Section title={settled ? t("What came of it") : gone ? t("Give this goal up?") : t("Is the goal reached?")}>
      <div className="stacked">
        {isOver(x) && x.state_by && (
          <p className="ticket-meta">
            <span className="muted">{settled ? (gone ? t("Given up by") : t("Reached, says")) : o.outdated ? t("Tickets were closed after it was marked as done by") : gone ? t("No person has said so yet. Given up by") : t("No person has said so yet. Marked as done by")}</span>
            <By of={x.state_by} />
            {x.state_at && <Time at={x.state_at} />}
          </p>
        )}
        {many > 0 &&
          (settled || many > AT_ONCE ? (
            <Section title={title} folded note={number(many)}>
              {against}
            </Section>
          ) : (
            against
          ))}
        <Folded title={t("Done on an agent's word")} all={o.finished.filter((f) => f.rests_on === "word")} />
        <Folded title={t("Shown, or confirmed by a person")} all={o.finished.filter((f) => f.rests_on === "shown" || f.rests_on === "person")} />
        {(o.hidden ?? 0) > 0 && <p className="muted">{plural(o.hidden ?? 0, { one: "1 ticket is somewhere you cannot see, so what came of it is not here.", other: "{n} tickets are somewhere you cannot see, so what came of them is not here." })}</p>}
        {!settled && (
          <div className="actions">
            <Act op="projects.edit" primary label={gone ? t("Give it up") : t("It is reached")} input={{ project: x.id, state: gone ? "cancelled" : "done" }} />
            {isOver(x) ? <Act op="projects.edit" label={t("It goes on")} input={{ project: x.id, state: "active" }} /> : p.add}
          </div>
        )}
      </div>
    </Section>
  );
}
