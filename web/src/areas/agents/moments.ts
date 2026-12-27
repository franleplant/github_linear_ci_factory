// What starts a workflow, as people say it. Each is an event with a condition (conditions.ts).
import { type WorkflowTrigger, events } from "../../api/ops.gen";
import { list, t } from "../../text";
import { categories } from "../tickets/state";
import { saySchedule } from "../workflows/schedule";
import { type MomentId, readMoment, readWhy } from "./conditions";

export type Moment = {
  id: MomentId;
  name: string;
  asks?: { what: "label" | "category" | "member"; label: string; without: string };
  /** The same with the value that it asks for. */
  said?: (value: string) => string;
  /** It happens in a repository or a channel, which has to be chosen. */
  in?: "repo" | "channel";
};

export const moments: Moment[] = [
  { id: "label", name: t("A ticket gets a label"), asks: { what: "label", label: t("Which label"), without: t("Any") }, said: (label) => t("A ticket gets the label {label}", { label }) },
  { id: "created", name: t("A ticket is made") },
  {
    id: "status",
    name: t("A ticket changes its status"),
    asks: { what: "category", label: t("To which"), without: t("Any") },
    said: (to) => t("A ticket changes to {status}", { status: to in categories ? categories[to as keyof typeof categories].name : to }),
  },
  { id: "given", name: t("A ticket is given to someone"), asks: { what: "member", label: t("To whom"), without: t("Anyone") }, said: () => t("A ticket is given to a certain member") },
  { id: "pull", name: t("A pull request is opened"), in: "repo" },
  { id: "merged", name: t("A pull request is merged"), in: "repo" },
  { id: "main-fails", name: t("A check of the default branch fails"), in: "repo" },
  { id: "check-fails", name: t("Any check fails"), in: "repo" },
  { id: "said", name: t("Someone writes in a channel"), in: "channel" },
];

/** What an event says, without how its data is to be read. */
export const sayEvent = (kind: string): string => t(events[kind] ?? kind).split(/\.(?: |$)/)[0] ?? kind;

/** What starts a workflow, in a few words. */
export function sayTrigger(x: WorkflowTrigger): string {
  if (x.event) {
    const read = readMoment(x);
    const moment = moments.find((m) => m.id === read?.id);
    const event = moment && read ? (read.value && moment.said ? moment.said(read.value) : moment.name) : sayEvent(x.event);
    const when = read ? read.rest : (x.when ?? "");
    const said = read?.byPerson ? t("{event}, by a person", { event }) : event;
    return when ? t("{event}, if {condition}", { event: said, condition: when }) : said;
  }
  if (x.schedule) return saySchedule(x.schedule, x.zone);
  if (x.request) return t("Web request {name}", { name: x.request });
  if (x.called) return t("Another workflow");
  return x.by_hand ? t("Someone, by hand") : t("Nothing yet");
}

/** Why something did not start a workflow, where that was one of the choices above. */
export function sayWhy(why: string): string | undefined {
  const read = readWhy(why);
  const status = (c: string) => (c in categories ? categories[c as keyof typeof categories].name : c);
  if (read?.id === "label") return read.found.length ? t("It got {found}, and not {wanted}.", { found: list(read.found), wanted: read.wanted }) : t("It did not get {wanted}.", { wanted: read.wanted });
  if (read?.id === "status") return t("It changed to {found}, and not to {wanted}.", { found: list(read.found.map(status)), wanted: status(read.wanted) });
  if (why.startsWith("event.by == 'person' does not hold")) return t("No person did it.");
  return undefined;
}
