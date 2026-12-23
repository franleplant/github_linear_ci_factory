// How tickets look wherever they appear.
import type { Brief, Category, ProposalState, Ticket } from "../../api/ops.gen";
import { useRead } from "../../api/client";
import { plural, shortDate, t } from "../../text";
import { type Mark, Row, Rows, StatusMark, Tag, type Tone, useNames } from "../../ui";
import type { Flow } from "./types";

export const priorities = [t("Urgent"), t("High"), t("Normal"), t("Low"), t("Lowest")];

export const categories: Record<Category, { mark: Mark; name: string; tone?: Tone }> = {
  triage: { mark: "dashed", name: t("Triage"), tone: "wait" },
  backlog: { mark: "dashed", name: t("Backlog") },
  not_started: { mark: "empty", name: t("Not started") },
  in_progress: { mark: "half", name: t("In progress"), tone: "active" },
  in_review: { mark: "half", name: t("In review"), tone: "active" },
  done: { mark: "done", name: t("Done"), tone: "good" },
  cancelled: { mark: "crossed", name: t("Cancelled") },
  duplicate: { mark: "crossed", name: t("Duplicate") },
};
export const isClosed = (c: Category): boolean => c === "done" || c === "cancelled" || c === "duplicate";

/** How the team works: its own names for statuses, types and fields. */
export function useFlow(team: string) {
  return useRead("teams.workflow", { team }, team !== "").data as Flow | undefined;
}

export type Any = Pick<Brief, "category" | "status" | "team"> & { waiting?: boolean; holder?: string | null; hold?: Ticket["hold"] };

/** The team's own word for where the ticket is, with who holds it or that it waits. */
export function State(p: { ticket: Any }) {
  const { category, status, team, waiting } = p.ticket;
  const holder = p.ticket.holder ?? p.ticket.hold?.holder;
  const name = useNames();
  const { mark, tone, name: usual } = categories[category];
  const own = useFlow(team)?.statuses.find((s) => s.id === status)?.name;
  const word = !own || own === status ? usual : t(own);
  if (holder)
    return (
      <StatusMark mark={mark} tone="active">
        {t("{status}, {name}", { status: word, name: name(holder) })}
      </StatusMark>
    );
  if (category === "not_started" && waiting)
    return (
      <StatusMark mark="paused" tone="wait">
        {t("Waiting")}
      </StatusMark>
    );
  return (
    <StatusMark mark={mark} {...(tone ? { tone } : {})}>
      {word}
    </StatusMark>
  );
}

const today = (): string => new Date().toISOString().slice(0, 10);
export const dayName = (day: string): string => shortDate(new Date(`${day}T12:00:00`).getTime());

/** What is worth knowing about a ticket in a list, and nothing that is as usual. */
function Meta(p: { ticket: Brief }) {
  const x = p.ticket;
  return (
    <span className="ticket-meta">
      {x.priority < 2 && <Tag {...(x.priority === 0 ? { tone: "bad" as const } : {})}>{priorities[x.priority]}</Tag>}
      {x.labels.map((l) => (
        <Tag key={l}>
          <bdi>{l}</bdi>
        </Tag>
      ))}
      {x.criteria > 0 && (
        <span className="tabular">{t("{supported} of {n} supported", { supported: x.supported, n: x.criteria })}</span>
      )}
      {x.rolled_over > 0 && <Tag tone="wait">{plural(x.rolled_over, { one: "Rolled over once", other: "Rolled over {n} times" })}</Tag>}
      {x.due && !isClosed(x.category) && <Tag {...(x.due < today() ? { tone: "bad" as const } : {})}>{t("Due {day}", { day: dayName(x.due) })}</Tag>}
    </span>
  );
}

const hasMeta = (x: Brief): boolean => x.priority < 2 || x.labels.length > 0 || x.criteria > 0 || x.rolled_over > 0 || (Boolean(x.due) && !isClosed(x.category));

export function TicketRows(p: { label: string; tickets: Brief[] }) {
  return (
    <Rows label={p.label}>
      {p.tickets.map((x) => (
        <Row key={x.id} id={x.id} title={x.title} to={`/tickets/t/${x.id}`} meta={hasMeta(x) && <Meta ticket={x} />} status={<State ticket={x} />} />
      ))}
    </Rows>
  );
}

const proposalStates: Record<ProposalState, { mark: Mark; name: string; tone?: Tone }> = {
  asked: { mark: "dashed", name: t("Waiting for a proposal"), tone: "wait" },
  written: { mark: "half", name: t("Ready to look at"), tone: "active" },
  created: { mark: "done", name: t("Created"), tone: "good" },
  dropped: { mark: "crossed", name: t("Dropped") },
};
export function ProposalMark(p: { state: ProposalState }) {
  const { mark, name, tone } = proposalStates[p.state];
  return (
    <StatusMark mark={mark} {...(tone ? { tone } : {})}>
      {name}
    </StatusMark>
  );
}
/** The first line of the goal is its title. */
export const titleOfGoal = (goal: string): string => goal.trim().split("\n")[0]?.slice(0, 200) ?? "";
