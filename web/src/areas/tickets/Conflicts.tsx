// Edits made without a connection that did not fit what others did meanwhile (TKT-21).
import type { ReactNode } from "react";
import { useRead } from "../../api/client";
import type { Conflict } from "../../api/ops.gen";
import { list, rich, t } from "../../text";
import { Act, Loaded, Notice, Reference, Said, Section, Time, Who } from "../../ui";
import { fieldNames } from "./history";
import { priorities } from "./state";

function value(c: Conflict): ReactNode {
  const v = c.theirs;
  if (c.field === "link") {
    const { other } = v as { other: string };
    return <Reference subject={`ticket:${other}`} />;
  }
  if (c.field === "priority") return priorities[Number(v)];
  if (v === null) return <span className="muted">{t("empty")}</span>;
  if (Array.isArray(v)) return <bdi>{list(v.map(String))}</bdi>;
  return <Said text={String(v)} />;
}

function OneConflict(p: { conflict: Conflict; withTicket: boolean }) {
  const c = p.conflict;
  const name = c.field === "link" ? t("link") : (fieldNames[c.field] ?? c.field.replace("fields.", ""));
  return (
    <li>
      {p.withTicket && <Reference subject={`ticket:${c.ticket}`} />}
      <p>
        {rich("{who} set the {field} without a connection, {when}:", { who: <Who key="who" id={c.by} />, field: <bdi key="field">{name}</bdi>, when: <Time key="when" at={c.at} /> })}
      </p>
      <div className="held-back">{value(c)}</div>
      <p className="muted small">{c.field === "link" ? t("This link would close a circle.") : t("Someone else had changed it by then, so it was not taken.")}</p>
      <div className="fact-actions">
        <Act op="tickets.settle_conflict" input={{ conflict: c.id, take: true }} label={t("Take it")} />
        <Act op="tickets.settle_conflict" input={{ conflict: c.id, take: false }} label={t("Keep the ticket as it is")} />
      </div>
    </li>
  );
}
const All = (p: { conflicts: Conflict[]; withTicket: boolean }) => (
  <ul className="memory" aria-label={t("Edits to decide on")}>
    {p.conflicts.map((c) => (
      <OneConflict key={c.id} conflict={c} withTicket={p.withTicket} />
    ))}
  </ul>
);

/** On the ticket's own page. */
export function ConflictsOf(p: { ticket: string }) {
  const all = useRead("tickets.conflicts", { ticket: p.ticket }).data?.items ?? [];
  if (all.length === 0) return null;
  return (
    <Section title={t("Edits to decide on")}>
      <All conflicts={all} withTicket={false} />
    </Section>
  );
}
export function Conflicts(p: { team: string }) {
  const read = useRead("tickets.conflicts", { team: p.team });
  return (
    <Loaded read={read}>
      {(r) =>
        r.items.length ? (
          <All conflicts={r.items} withTicket />
        ) : (
          <Notice title={t("Nothing to decide")}>
            <p>{t("When someone edits tickets without a connection, and others change the same thing meanwhile, both are kept and you choose here.")}</p>
          </Notice>
        )
      }
    </Loaded>
  );
}
