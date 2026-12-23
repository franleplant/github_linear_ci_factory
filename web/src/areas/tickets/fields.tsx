// The fields of a ticket, for adding and for editing one.
import type { Flow, Ops, Ticket } from "./types";
import { t } from "../../text";
import { SelectField, TextField } from "../../ui";
import { priorities } from "./state";

const words = (form: FormData, name: string): string[] =>
  String(form.get(name) ?? "")
    .split(",")
    .map((x) => x.trim())
    .filter(Boolean);
const lines = (form: FormData, name: string): string[] =>
  String(form.get(name) ?? "")
    .split("\n")
    .map((x) => x.trim())
    .filter(Boolean);
const text = (form: FormData, name: string): string => String(form.get(name) ?? "").trim();

/** What was typed, and which fields were emptied. */
export function fieldsOf(form: FormData): Omit<Ops["tickets.update"]["input"], "ticket" | "title" | "clear"> & { title: string } {
  const estimate = text(form, "estimate");
  const due = text(form, "due");
  return {
    title: text(form, "title"),
    description: String(form.get("description") ?? ""),
    priority: Number(form.get("priority")),
    type: text(form, "type"),
    labels: words(form, "labels"),
    criteria: lines(form, "criteria"),
    ...(estimate ? { estimate: Number(estimate) } : {}),
    ...(due ? { due } : {}),
  };
}
export function cleared(form: FormData): string[] {
  return ["estimate", "due"].filter((name) => !text(form, name));
}

export function TicketFields(p: { flow: Flow | undefined; ticket?: Ticket }) {
  const x = p.ticket;
  return (
    <>
      <TextField name="title" label={t("Title")} required maxLength={500} autoFocus defaultValue={x?.title ?? ""} />
      <TextField name="description" label={t("Description")} rows={5} defaultValue={x?.description ?? ""} />
      <TextField
        name="criteria"
        label={t("Acceptance criteria")}
        hint={t("What has to be true for this to be done, one on each line. Evidence is asked for each.")}
        rows={3}
        defaultValue={x?.criteria.map((c) => c.text).join("\n") ?? ""}
      />
      <div className="side-by-side">
        <SelectField name="priority" label={t("Priority")} defaultValue={String(x?.priority ?? 2)} options={priorities.map((name, i) => ({ value: String(i), name }))} />
        <SelectField name="type" label={t("Type")} defaultValue={x?.type ?? "task"} options={(p.flow?.types ?? [{ id: "task", name: t("Task") }]).map((k) => ({ value: k.id, name: t(k.name) }))} />
        <TextField name="due" label={t("Due")} type="date" defaultValue={x?.due ?? ""} />
        <TextField name="estimate" label={t("Estimate")} type="number" defaultValue={x?.estimate?.toString() ?? ""} />
      </div>
      <TextField name="labels" label={t("Labels")} hint={t("Separated by commas.")} defaultValue={x?.labels.join(", ") ?? ""} />
    </>
  );
}
