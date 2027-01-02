// How tickets look wherever they appear.
import type { ReactNode } from "react";
import { Link } from "react-router";
import type { Brief, Category, FieldType, ProposalState, Ticket } from "../../api/ops.gen";
import { useAll, useRead } from "../../api/client";
import { dayAt, dayRange, plural, rich, shortDate, t } from "../../text";
import { Facts, type Mark, Peek, Reference, Rows, StatusMark, Tag, Time, type Tone, Who, WishMark, useMembers, useNames, usePrefs } from "../../ui";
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
export function StateName(p: { of: Category }) {
  const { mark, tone, name } = categories[p.of];
  return (
    <StatusMark mark={mark} {...(tone ? { tone } : {})}>
      {name}
    </StatusMark>
  );
}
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

export const dayName = (day: string): string => shortDate(new Date(`${day}T12:00:00`).getTime());
const noon = (day: string): number => new Date(`${day}T12:00:00`).getTime();
export const daysName = (from: string, to: string): string => (from === to ? dayName(from) : dayRange(noon(from), noon(to)));

/** Shown of each ticket unless someone chose otherwise, and only where it is not as usual. */
export const usualFields = ["priority", "labels", "criteria", "rolled_over", "wanted", "due"];

const has: Record<string, (x: Brief) => boolean> = {
  priority: (x) => x.priority < 2,
  labels: (x) => x.labels.length > 0,
  criteria: (x) => x.criteria > 0,
  rolled_over: (x) => x.rolled_over > 0,
  wanted: (x) => (x.wanted ?? 0) > 0,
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

/** What one of the team's own fields says. */
export function OwnValue(p: { type: FieldType | undefined; value: unknown }) {
  if (p.type === "member") return <Who id={String(p.value)} />;
  if (p.type === "date") return dayName(String(p.value));
  if (p.type === "flag") return p.value ? t("Yes") : t("No");
  return <bdi>{String(p.value)}</bdi>;
}
/** In a list there is no heading above it, so it says which field it is. */
function Own(p: { ticket: Brief; field: string }) {
  const def = useFlow(p.ticket.team)?.fields.find((f) => f.id === p.field);
  return <Tag>{rich("{field}: {value}", { field: <bdi key="field">{def?.name ?? p.field}</bdi>, value: <OwnValue key="value" type={def?.type} value={own(p.ticket, p.field)} /> })}</Tag>;
}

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
    case "wanted":
      return <span>{plural(x.wanted ?? 0, { one: "1 customer wants it", other: "{n} customers want it" })}</span>;
    case "due":
      return <Tag {...((x.due ?? "") < dayAt() ? { tone: "bad" as const } : {})}>{t("Due {day}", { day: dayName(x.due ?? "") })}</Tag>;
    case "assignee":
      return <Who id={x.assignee ?? ""} />;
    case "estimate":
      return <span className="tabular">{t("Estimated at {n}", { n: x.estimate ?? 0 })}</span>;
    case "project":
      return <Reference subject={`project:${x.project}`} plain />;
    case "cycle":
      return <span>{cycleName(x.cycle ?? "")}</span>;
    default:
      return <Own ticket={x} field={p.field} />;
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

/** Three bars, as many of them filled as it matters. Urgent stands out. */
function Priority(p: { of: number }) {
  return (
    <svg className="priority" viewBox="0 0 14 14" role="img" aria-label={t("Priority: {name}", { name: priorities[p.of] ?? "" })} data-urgent={p.of === 0}>
      <title>{priorities[p.of]}</title>
      {p.of === 0 ? (
        <>
          <rect x="0.500" y="0.500" width="13" height="13" rx="3.500" fill="currentColor" />
          <path d="M7 3.500v4M7 9.500v1.300" stroke="var(--bg)" strokeWidth="1.700" />
        </>
      ) : (
        [0, 1, 2].map((i) => <rect key={i} x={1 + i * 4.5} y={8 - i * 3} width="3" height={4 + i * 3} rx="1" fill={i < 4 - p.of ? "currentColor" : "var(--rim)"} />)
      )}
    </svg>
  );
}

/** What has a column of its own, and so is not repeated beside the title. */
const columns = ["priority", "criteria", "assignee"];
/** Without a choice of fields a list says of each ticket only what makes someone act now. All else is one click away, on its page. */
const pressing = (x: Brief): string[] => (x.due && x.due < dayAt() ? ["due"] : []);

/** What a list says of a finished ticket that is not to be taken as done just like that. */
export function OnWord(p: { ticket: Brief }) {
  if (p.ticket.word === "left") return <Tag tone="wait">{t("Something is left")}</Tag>;
  if (p.ticket.word === "shaken") return <Tag tone="wait">{t("What it was built on was opened again")}</Tag>;
  if (p.ticket.word === "said") return <Tag>{t("Only its agent says so")}</Tag>;
  return null;
}

/** What the list leaves out of a ticket, for whoever stays on it. */
function MoreOf(p: { ticket: Brief }) {
  const x = p.ticket;
  const rest = usualFields.filter((f) => !columns.includes(f));
  return (
    <Facts
      facts={[
        [t("Status"), <State key="state" ticket={{ ...x, holder: null }} />],
        [t("Priority"), priorities[x.priority]],
        ...(x.criteria > 0 ? [[t("Evidence"), t("{supported} of {n} supported", { supported: x.supported, n: x.criteria })] as [string, string]] : []),
        ...(hasMeta(x, rest) ? [[t("Also"), <Meta key="meta" ticket={x} fields={rest} />] as [string, ReactNode]] : []),
        [t("Changed"), <Time key="at" at={x.updated_at} />],
      ]}
    />
  );
}

/** An agent had it and nobody goes on with it, which looks like a new one otherwise. */
function Stopped(p: { agent: string }) {
  const name = useMembers().get(p.agent)?.name;
  return <span>{name ? rich("{who} stopped", { who: <bdi key="who">{name}</bdi> }) : t("An agent stopped")}</span>;
}

/** Tickets in columns that line up. `plain` where all of them are in the same state, which is said above them. */
export function TicketRows(p: { label: string; tickets: Brief[]; fields?: string[]; plain?: boolean }) {
  // Someone who looks over a list sees which work goes no further without an answer.
  const asked = new Set(useAll("decisions.list", {}).data?.items.flatMap((x) => x.decision.about) ?? []);
  const { full } = usePrefs();
  const few = !p.fields && !full;
  const fields = p.fields ?? usualFields;
  return (
    <Rows label={p.label} className={`ticket-rows${p.plain ? " plain-state" : ""}${few ? " few" : ""}`}>
      {p.tickets.map((x) => {
        const who = x.holder ?? x.assignee;
        const beside = few ? pressing(x) : fields.filter((f) => !columns.includes(f));
        return (
          <li className="row" key={x.id}>
            <Choose ticket={x} />
            {fields.includes("priority") && (few && x.priority > 0 ? <span className="priority" /> : <Priority of={x.priority} />)}
            <span className="mono muted">{x.id}</span>
            <span className="ticket-title">
              <Link className="row-main" to={`/tickets/t/${x.id}`}>
                <span className="name" dir="auto">
                  {x.title}
                </span>
              </Link>
              {hasMeta(x, beside) && <Meta ticket={x} fields={beside} />}
              {asked.has(`ticket:${x.id}`) && <Tag tone="wait">{t("Waits for an answer")}</Tag>}
              {x.holder && !few && <WishMark subject={`ticket:${x.id}`} />}
              <OnWord ticket={x} />
              {x.stopped && (
                <Tag long>
                  <Stopped agent={x.stopped} />
                </Tag>
              )}
              {p.plain && x.waiting && <Tag tone="wait">{t("Waiting")}</Tag>}
            </span>
            {!p.plain && (
              <span className="ticket-state">
                <State ticket={{ ...x, holder: null }} />
              </span>
            )}
            {!few && (
              <span className="ticket-criteria muted">
                {fields.includes("criteria") && x.criteria > 0 && (
                  <>
                    <span aria-hidden="true">{`${x.supported}/${x.criteria}`}</span>
                    <span className="unseen">{t("{supported} of {n} supported", { supported: x.supported, n: x.criteria })}</span>
                  </>
                )}
              </span>
            )}
            <span className="ticket-who">{who && <Who id={who} />}</span>
            {!few && (
              <span className="ticket-age muted">
                <Time at={x.updated_at} style="age" />
              </span>
            )}
            {few && (
              <Peek>
                <MoreOf ticket={x} />
              </Peek>
            )}
          </li>
        );
      })}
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
