// What came from outside the team, and what to do with it (PLAN-4). The one that is open is
// beside the list, and one letter answers it and opens the next.
import { ChevronLeft } from "lucide-react";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { Link, useNavigate, useSearchParams } from "react-router";
import { useAll, useRead } from "../../api/client";
import type { Alike, Brief, Suggested } from "../../api/ops.gen";
import { list, plural, rich, t } from "../../text";
import { Act, By, FormButton, Loaded, Notice, Reference, Repeated, Rows, Said, Tag, TextField, Time, Who } from "../../ui";
import { isFree } from "../../ui/arrival";
import { priorities, useFlow } from "./state";

// Whoever waited longest comes first.
export const useTriage = (team: string) => useRead("views.show", { look: { teams: [team], filter: { categories: ["triage"] }, sort: "created", reverse: true }, limit: 200 }, team !== "");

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

const wide = () => matchMedia("(min-width: 1001px)").matches;

function TriageRow(p: { ticket: Brief; here: boolean }) {
  const go = useNavigate();
  const to = `?ticket=${p.ticket.id}`;
  return (
    <li className="row triage-row">
      <Link className="row-main" to={to} aria-current={p.here || undefined} onFocus={() => wide() && !p.here && void go(to, { replace: true })}>
        <span className="name" dir="auto">
          {p.ticket.title}
        </span>
      </Link>
      <span className="muted small tabular">
        <Time at={p.ticket.created_at} style="age" />
      </span>
    </li>
  );
}

/** What someone wrote, with the three answers to it above, so that they stay where they are from one to the next. */
function TriageOpen(p: { ticket: Brief; writes: boolean; accept: string; later: string; onSettled: () => void }) {
  const x = p.ticket;
  const read = useRead("tickets.get", { ticket: x.id });
  return (
    <article className="triage-open" aria-labelledby="triage-open-title">
      <p className="triage-line muted small">
        <Link className="icon-button triage-back" to="." aria-label={t("Back to the list")}>
          <ChevronLeft aria-hidden="true" />
        </Link>
        {read.data && <By of={read.data.ticket.created_by} />}
        <Time at={x.created_at} />
        <span className="mono">{x.id}</span>
      </p>
      <h2 id="triage-open-title">
        <Link to={`/tickets/t/${x.id}`} dir="auto">
          {x.title}
        </Link>
      </h2>
      {p.writes && (
        <div className="fact-actions">
          <Act op="tickets.set_status" keys="a" primary input={{ ticket: x.id, status: p.accept }} label={t("Accept")} done={t("Accepted. It is ready to start.")} onDone={p.onSettled} />
          <Act op="tickets.set_status" keys="b" input={{ ticket: x.id, status: p.later }} label={t("Put in backlog")} done={t("Put in the backlog")} onDone={p.onSettled} />
          <FormButton op="tickets.cancel" letter="d" label={t("Decline")} submit={t("Decline")} input={(form) => ({ ticket: x.id, reason: String(form.get("reason")) })} onDone={p.onSettled}>
            <TextField name="reason" label={t("Why it will not be done")} required autoFocus rows={2} />
          </FormButton>
        </div>
      )}
      <Loaded read={read}>{(d) => (d.ticket.description ? <Said text={d.ticket.description} /> : <p className="muted">{t("No description.")}</p>)}</Loaded>
      {/* Keys are for the three answers. */}
      <Repeated value={true}>
        <Suggestions ticket={x.id} team={x.team} labels={x.labels} />
      </Repeated>
    </article>
  );
}

/** The one that is open stays while others arrive. Once it is settled, the one that took its place opens. */
function InTriage(p: { team: string; tickets: Brief[]; onSettled: (id: string) => void }) {
  const { tickets } = p;
  const [query] = useSearchParams();
  const asked = query.get("ticket");
  const flow = useFlow(p.team);
  const first = (category: string): string => flow?.statuses.find((s) => s.category === category)?.id ?? category;
  const writes = useAll("access.teams", {}).data?.items.some((x) => x.scope === `team:${p.team}` && x.access !== "read") ?? false;
  const last = useRef<{ id: string; index: number; asked: string | null } | null>(null);
  const id = last.current?.asked === asked ? last.current.id : asked;
  let index = tickets.findIndex((x) => x.id === id);
  if (index < 0) index = Math.min(last.current?.index ?? 0, tickets.length - 1);
  const open = tickets[index] as Brief;
  last.current = { id: open.id, index, asked };
  // It is there at once when this one is settled.
  const next = tickets[index + 1]?.id ?? "";
  useRead("tickets.get", { ticket: next }, next !== "");

  const box = useRef<HTMLDivElement>(null);
  const before = useRef(open.id);
  // What was settled took the focus with it. The next one gets it, so the keyboard goes on from there.
  useEffect(() => {
    if (before.current !== open.id && isFree() && wide()) box.current?.querySelector<HTMLElement>("[aria-current]")?.focus();
    before.current = open.id;
  }, [open.id]);
  return (
    <div ref={box} className="triage" data-open={asked !== null}>
      <div className="triage-list">
        <Rows label={t("Triage")}>
          {tickets.map((x) => (
            <TriageRow key={x.id} ticket={x} here={x === open} />
          ))}
        </Rows>
      </div>
      <TriageOpen key={open.id} ticket={open} writes={writes} accept={first("not_started")} later={first("backlog")} onSettled={() => p.onSettled(open.id)} />
    </div>
  );
}

export function Triage(p: { team: string }) {
  const read = useTriage(p.team);
  // What was answered goes at once, before the list is read again.
  const [settled, setSettled] = useState<string[]>([]);
  return (
    <Loaded read={read}>
      {(r) => {
        const all = r.groups.flatMap((g) => g.tickets).filter((x) => !settled.includes(x.id));
        return all.length ? (
          <InTriage team={p.team} tickets={all} onSettled={(id) => setSettled((now) => [...now, id])} />
        ) : (
          <Notice title={t("Nothing to decide")}>
            <p>{t("Tickets from people outside the team arrive here, also those sent through the public form. The team decides what becomes of each.")}</p>
          </Notice>
        );
      }}
    </Loaded>
  );
}
