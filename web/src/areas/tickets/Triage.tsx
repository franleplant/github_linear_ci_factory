// What came from outside the team, and what to do with it (PLAN-4).
import type { ReactNode } from "react";
import { useRead } from "../../api/client";
import type { Alike, Brief, Suggested } from "../../api/ops.gen";
import { list, plural, rich, t } from "../../text";
import { Act, FormButton, Loaded, Notice, Reference, Tag, TextField, Time, Who } from "../../ui";
import { priorities, useFlow } from "./state";

export const useTriage = (team: string) => useRead("views.show", { look: { teams: [team], filter: { categories: ["triage"] }, sort: "created" }, limit: 200 }, team !== "");

/** Which tickets a suggestion was taken from. */
function Because(p: { of: Suggested }) {
  return (
    <details className="because">
      <summary>{plural(p.of.of, { one: "From 1 similar ticket", other: "From {speaks} of {n} similar tickets" }, { speaks: p.of.speaks })}</summary>
      <ul className="plain">
        {p.of.because.map((id) => (
          <li key={id}>
            <Reference subject={`ticket:${id}`} />
          </li>
        ))}
      </ul>
    </details>
  );
}

function Duplicate(p: { ticket: string; other: Alike }) {
  const x = p.other;
  return (
    <li>
      <Reference subject={`ticket:${x.ticket.id}`} />
      <span className="muted small">{rich("Both say {words}", { words: <bdi>{list(x.shared)}</bdi> })}</span>
      <Act op="tickets.link" input={{ ticket: p.ticket, kind: "duplicate_of", other: x.ticket.id }} label={t("It is the same")} done={t("Closed as a duplicate")} />
    </li>
  );
}

/** What similar tickets suggest for this one. Nothing is set until someone presses it. */
export function Suggestions(p: { ticket: string; team: string; labels: string[] }) {
  const { ticket } = p;
  const s = useRead("tickets.suggest", { ticket }).data;
  if (!s) return null;
  const rows: [string, ReactNode, Suggested, ReactNode][] = [];
  if (s.owner) rows.push([t("Owner"), <Who key="who" id={s.owner.value} />, s.owner, <Act key="do" op="tickets.update" input={{ ticket, assignee: s.owner.value }} label={t("Assign")} />]);
  if (s.priority) {
    const priority = Number(s.priority.value);
    rows.push([t("Priority"), priorities[priority], s.priority, <Act key="do" op="tickets.update" input={{ ticket, priority }} label={t("Set priority")} />]);
  }
  for (const l of s.labels) rows.push([t("Label"), <Tag key="tag"><bdi>{l.value}</bdi></Tag>, l, <Act key="do" op="tickets.update" input={{ ticket, labels: [...p.labels, l.value] }} label={t("Add label")} />]);
  if (rows.length === 0 && s.duplicates.length === 0) return null;
  return (
    <div className="suggestions">
      {s.duplicates.length > 0 && (
        <>
          <h3>{t("Probably the same as")}</h3>
          <ul className="plain duplicates">
            {s.duplicates.map((d) => (
              <Duplicate key={d.ticket.id} ticket={ticket} other={d} />
            ))}
          </ul>
        </>
      )}
      {rows.length > 0 && (
        <>
          <h3>{t("Suggested")}</h3>
          <ul className="plain suggested">
            {rows.map(([name, value, of, act]) => (
              <li key={`${name}:${of.value}`}>
                <span className="muted">{name}</span>
                <span>{value}</span>
                <Because of={of} />
                {act}
              </li>
            ))}
          </ul>
        </>
      )}
    </div>
  );
}

function OneInTriage(p: { ticket: Brief; accept: string; later: string }) {
  const x = p.ticket;
  return (
    <li>
      <h2>
        <Reference subject={`ticket:${x.id}`} plain />
      </h2>
      <p className="muted small">{rich("Arrived {when}", { when: <Time key="when" at={x.created_at} /> })}</p>
      <Suggestions ticket={x.id} team={x.team} labels={x.labels} />
      <div className="fact-actions">
        <Act op="tickets.set_status" input={{ ticket: x.id, status: p.accept }} label={t("Accept")} done={t("Accepted. It is ready to start.")} />
        <Act op="tickets.set_status" input={{ ticket: x.id, status: p.later }} label={t("Put in backlog")} done={t("Put in the backlog")} />
        <FormButton op="tickets.cancel" label={t("Decline")} submit={t("Decline")} input={(form) => ({ ticket: x.id, reason: String(form.get("reason")) })}>
          <TextField name="reason" label={t("Why it will not be done")} required autoFocus rows={2} />
        </FormButton>
      </div>
    </li>
  );
}

export function Triage(p: { team: string }) {
  const read = useTriage(p.team);
  const flow = useFlow(p.team);
  const first = (category: string): string => flow?.statuses.find((s) => s.category === category)?.id ?? category;
  return (
    <Loaded read={read}>
      {(r) => {
        const all = r.groups.flatMap((g) => g.tickets);
        return all.length ? (
          <ul className="memory triage" aria-label={t("Triage")}>
            {all.map((x) => (
              <OneInTriage key={x.id} ticket={x} accept={first("not_started")} later={first("backlog")} />
            ))}
          </ul>
        ) : (
          <Notice title={t("Nothing to decide")}>
            <p>{t("Tickets from people outside the team arrive here, also those sent through the public form. The team decides what becomes of each.")}</p>
          </Notice>
        );
      }}
    </Loaded>
  );
}
