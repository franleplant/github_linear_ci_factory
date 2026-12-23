// How tickets look wherever they appear.
import type { Brief, Category, ProposalState, Ticket } from "../../api/ops.gen";
import { useRead } from "../../api/client";
import { plural, shortDate, t } from "../../text";
import { type Mark, Reference, Row, Rows, StatusMark, Tag, type Tone, Who, useNames } from "../../ui";
import { Choose } from "./Choose";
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

export const useMe = (): string | undefined => useRead("access.me", {}).data?.id;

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

/** Shown of each ticket unless someone chose otherwise, and only where it is not as usual. */
export const usualFields = ["priority", "labels", "criteria", "rolled_over", "due"];

const has: Record<string, (x: Brief) => boolean> = {
  priority: (x) => x.priority < 2,
  labels: (x) => x.labels.length > 0,
  criteria: (x) => x.criteria > 0,
  rolled_over: (x) => x.rolled_over > 0,
  due: (x) => Boolean(x.due) && !isClosed(x.category),
  assignee: (x) => Boolean(x.assignee) && !x.holder,
  estimate: (x) => x.estimate != null,
  project: (x) => Boolean(x.project),
  cycle: (x) => Boolean(x.cycle),
};
const own = (x: Brief, field: string): unknown => (x.fields as Record<string, unknown>)[field];
const known = (x: Brief, field: string): boolean => has[field]?.(x) ?? own(x, field) !== undefined;
export const hasMeta = (x: Brief, fields = usualFields): boolean => fields.some((f) => known(x, f));
export const cycleName = (id: string): string => t("Cycle {n}", { n: Number(id.slice(id.lastIndexOf("-") + 1)) });

function Field(p: { ticket: Brief; field: string }) {
  const x = p.ticket;
  switch (p.field) {
    case "priority":
      return <Tag {...(x.priority === 0 ? { tone: "bad" as const } : {})}>{priorities[x.priority]}</Tag>;
    case "labels":
      return x.labels.map((l) => (
        <Tag key={l}>
          <bdi>{l}</bdi>
        </Tag>
      ));
    case "criteria":
      return <span className="tabular">{t("{supported} of {n} supported", { supported: x.supported, n: x.criteria })}</span>;
    case "rolled_over":
      return <Tag tone="wait">{plural(x.rolled_over, { one: "Rolled over once", other: "Rolled over {n} times" })}</Tag>;
    case "due":
      return <Tag {...((x.due ?? "") < today() ? { tone: "bad" as const } : {})}>{t("Due {day}", { day: dayName(x.due ?? "") })}</Tag>;
    case "assignee":
      return <Who id={x.assignee ?? ""} />;
    case "estimate":
      return <span className="tabular">{t("Estimated at {n}", { n: x.estimate ?? 0 })}</span>;
    case "project":
      return <Reference subject={`project:${x.project}`} plain />;
    case "cycle":
      return <span>{cycleName(x.cycle ?? "")}</span>;
    default:
      return (
        <Tag>
          <bdi>{String(own(x, p.field))}</bdi>
        </Tag>
      );
  }
}
export function Meta(p: { ticket: Brief; fields?: string[] }) {
  return (
    <span className="ticket-meta">
      {(p.fields ?? usualFields)
        .filter((f) => known(p.ticket, f))
        .map((f) => (
          <Field key={f} ticket={p.ticket} field={f} />
        ))}
    </span>
  );
}

export function TicketRows(p: { label: string; tickets: Brief[]; fields?: string[] }) {
  return (
    <Rows label={p.label}>
      {p.tickets.map((x) => (
        <Row key={x.id} lead={<><Choose ticket={x} /><span className="mono muted">{x.id}</span></>} title={x.title} to={`/tickets/t/${x.id}`} meta={hasMeta(x, p.fields) && <Meta ticket={x} {...(p.fields ? { fields: p.fields } : {})} />} status={<State ticket={x} />} />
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
