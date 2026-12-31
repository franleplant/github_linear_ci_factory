// How a ticket came to where it stands: what each one who had it left for the next, and what was decided
// on the way. The history below says that a note was written, and this says what was in it.
import { useRead } from "../../api/client";
import type { DecisionOut, Note } from "../../api/ops.gen";
import { plural, rich, t } from "../../text";
import { Reference, Said, Section, Time, Who } from "../../ui";
import { ChangeIt } from "../chat/Decision";

type Moment = { at: number; note: Note } | { at: number; decided: DecisionOut };

/** Notes that say nothing new are left out: agents often write the same again before they go on. */
export function telling(notes: Note[]): Note[] {
  const oldest = [...notes].reverse();
  return oldest.filter((n, i) => {
    const before = oldest[i - 1];
    return !before || n.progress !== before.progress || n.findings !== before.findings;
  });
}

export function CameBefore(p: { ticket: string; latest: number | undefined }) {
  // The first page has the latest 20, and a ticket with more of them tells no story any more.
  const notes = useRead("tickets.notes", { ticket: p.ticket }).data;
  const decisions = useRead("decisions.list", { about: `ticket:${p.ticket}` }).data?.items ?? [];
  // The latest note is shown in full above.
  const earlier = telling(notes?.items ?? []).filter((n) => n.seq !== p.latest);
  const decided = decisions.filter((d) => d.decision.chosen != null);
  if (!notes || earlier.length + decided.length === 0) return null;
  const all: Moment[] = [...earlier.map((note) => ({ at: note.at, note })), ...decided.map((d) => ({ at: d.decision.closed_at ?? d.decision.asked_at, decided: d }))].sort((a, b) => a.at - b.at);
  const says = [earlier.length > 0 && plural(earlier.length, { one: "{n} note", other: "{n} notes" }), decided.length > 0 && plural(decided.length, { one: "{n} decision", other: "{n} decisions" })];
  return (
    <Section title={t("How it came to this")} folded note={says.filter(Boolean).join(", ")}>
      <ol className="came-before">
        {all.map((m) => (
          <li key={"note" in m ? m.note.seq : m.decided.decision.id}>{"note" in m ? <Left of={m.note} /> : <Decided of={m.decided} />}</li>
        ))}
      </ol>
      {notes.next && <p className="muted small">{t("There are older notes. These are the latest.")}</p>}
    </Section>
  );
}
function Left(p: { of: Note }) {
  const n = p.of;
  return (
    <>
      <p className="muted small">
        <Who id={n.author.member} /> <Time at={n.at} />
      </p>
      {n.progress && <Said text={n.progress} />}
      {n.findings && (
        <div className="learned">
          <span className="muted small">{t("Learned")}</span>
          <Said text={n.findings} />
        </div>
      )}
      {!n.progress && !n.findings && n.next && <Said text={n.next} />}
    </>
  );
}
function Decided(p: { of: DecisionOut }) {
  const { decision: d } = p.of;
  const chosen = d.options[d.chosen ?? -1]?.label ?? "";
  return (
    <>
      <p className="muted small">
        {d.closed_by ? rich("{who} decided {when}", { who: <Who key="who" id={d.closed_by.member} />, when: <Time key="when" at={d.closed_at ?? 0} /> }) : rich("Decided {when} without an answer, as the agent proposed", { when: <Time key="when" at={d.closed_at ?? 0} /> })}
      </p>
      <p>
        <Reference subject={`decision:${d.id}`} plain /> <strong dir="auto">{chosen}</strong> {p.of.can_change && <ChangeIt id={d.id} />}
      </p>
      {d.comment && <Said text={d.comment} />}
    </>
  );
}
