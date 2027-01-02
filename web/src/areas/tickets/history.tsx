import type { ReactNode } from "react";
import { type Category, type Happened, events } from "../../api/ops.gen";
import { list, rich, t } from "../../text";
import { By, Reference, Who, useTeams } from "../../ui";
import { categories } from "./state";

type Data = Record<string, string | number | boolean | string[] | null | undefined>;
/** What happened, in a sentence that calls the ticket "it". `undefined` where another line already says it. */
export function sentence(h: Happened, ticket: string): ReactNode | undefined {
  const d = h.event.data as Data;
  const by = h.actor.route === "system" ? null : <By of={h.actor} />;
  const other = d.other && (d.ticket === ticket ? d.other : d.ticket);
  const link = other ? <Reference subject={`${d.kind === "pull_request" ? "pull" : d.kind === "run" || d.kind === "decision" ? d.kind : "ticket"}:${other}`} plain /> : null;
  switch (h.event.kind) {
    case "ticket.created":
      return rich("{who} added it", { who: by });
    case "ticket.changed": {
      // To whom it was assigned has an event of its own.
      const fields = (d.fields as string[]).filter((f) => f !== "assignee");
      return fields.length > 0 ? rich("{who} edited the {fields}", { who: by, fields: list(fields.map(fieldName)) }) : undefined;
    }
    case "ticket.assigned":
      return d.member ? rich("{who} assigned it to {member}", { who: by, member: <Who id={String(d.member)} /> }) : by ? rich("{who} assigned it to nobody", { who: by }) : t("Nobody has it now");
    case "ticket.moved": {
      // These causes have an event of their own, which says more.
      const told = ["claimed", "hold_ended", "taken_over", "reopened"];
      if (told.includes(String(d.cause))) return undefined;
      const to = categories[d.to as Category].name;
      return by ? rich("{who} moved it to {status}", { who: by, status: to }) : t("It moved to {status} by itself", { status: to });
    }
    case "ticket.moved_team":
      return rich("{who} moved it from {one} to {other}", { who: by, one: <TeamName id={String(d.from)} />, other: <TeamName id={String(d.to)} /> });
    case "ticket.closed":
    // The edit says that the labels changed.
    case "ticket.labelled":
      return undefined;
    case "ticket.claimed":
      return rich("{who} took it", { who: h.actor.member === d.holder ? by : <Who id={String(d.holder)} /> });
    case "ticket.taken_over":
      return rich("{who} took it over from {holder}", { who: by, holder: <Who id={String(d.from)} /> });
    case "ticket.given_to_another":
      return rich("{who} took it from {holder}, for another agent to do", { who: by, holder: <Who id={String(d.from)} /> });
    case "ticket.released":
      // Nobody did it if the run of whoever held it ended.
      // Somebody else ended it, which the next line says.
      if (by && h.actor.member !== d.holder) return undefined;
      return by ? rich("{who} gave it back", { who: by }) : rich("{who} stopped, and let go of it", { who: <Who id={String(d.holder)} /> });
    case "ticket.hold_expired":
      return rich("{who} gave no sign, so others can take it", { who: <Who id={String(d.holder)} /> });
    case "ticket.noted":
      return rich("{who} wrote a note", { who: by });
    case "ticket.partly_done":
      return t("Its agent said that something is left");
    case "ticket.left_undone":
      if (!d.holder) return t("Its agent stopped before it was finished");
      if (d.silent) return rich("Nothing was heard from {who} for hours", { who: <Who id={String(d.holder)} /> });
      return rich("{who} stopped before it was finished", { who: <Who id={String(d.holder)} /> });
    case "ticket.shaken":
      return t("Something that it was built on was opened again");
    case "ticket.agreed":
      return rich("{who} agreed to what an agent made of it", { who: by });
    case "ticket.confirmed":
      return rich("{who} said that it is done as it is", { who: by });
    case "ticket.reopened":
      return by ? rich("{who} opened it again", { who: by }) : t("It was opened again by itself");
    case "ticket.linked":
      return rich("{who} linked it with {other}", { who: by, other: link });
    case "ticket.unlinked":
      return rich("{who} removed the link with {other}", { who: by, other: link });
    case "ticket.ready":
      return t("Nothing holds it up any more");
    default:
      return t(events[h.event.kind] ?? h.event.kind);
  }
}
function TeamName(p: { id: string }) {
  return <bdi>{useTeams().get(p.id) ?? t("another team")}</bdi>;
}
/** The team's own fields are known by an identifier made from their name. */
export const fieldName = (f: string): string => fieldNames[f] ?? f.replace(/^fields\./, "").replaceAll("_", " ");
const fieldNames: Record<string, string> = {
  title: t("title"),
  description: t("description"),
  priority: t("priority"),
  type: t("type"),
  labels: t("labels"),
  criteria: t("acceptance criteria"),
  proof: t("evidence it needs"),
  due: t("due date"),
  start: t("start date"),
  estimate: t("estimate"),
  assignee: t("assignee"),
};
