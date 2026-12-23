// The fields of a ticket, for adding and for editing one.
import type { FieldDef } from "../../api/ops.gen";
import type { Flow, Ops, Ticket } from "./types";
import { t } from "../../text";
import { type Option, SelectField, TextField, useMembers } from "../../ui";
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

type Fields = Record<string, unknown>;
const nameOf = (f: FieldDef): string => `own.${f.id}`;

/** What was typed into the team's own fields. Of a ticket that is there, only what is different now. */
function ownFields(form: FormData, flow: Flow | undefined, now: Fields): Fields {
  const typed = (f: FieldDef): unknown => {
    const v = text(form, nameOf(f));
    if (!v) return null;
    if (f.type === "number") return Number(v);
    return f.type === "flag" ? v === "true" : v;
  };
  return Object.fromEntries((flow?.fields ?? []).map((f) => [f.id, typed(f)]).filter(([id, v]) => v !== (now[id as string] ?? null)));
}

/** What was typed, and which fields were emptied. */
export function fieldsOf(form: FormData, flow: Flow | undefined, now: Fields = {}): Omit<Ops["tickets.update"]["input"], "ticket" | "title" | "clear"> & { title: string } {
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
    fields: ownFields(form, flow, now),
  };
}
export function cleared(form: FormData): string[] {
  return ["estimate", "due"].filter((name) => !text(form, name));
}

/** One of the team's own fields, as something to fill in. */
function OwnField(p: { field: FieldDef; now: unknown }) {
  const { field: f } = p;
  const members = useMembers();
  const now = p.now == null ? "" : String(p.now);
  const of = (options: Option[]) => (
    // What it says now can be a choice that was taken away since. It stays until someone changes it.
    <SelectField name={nameOf(f)} label={f.name} defaultValue={now} options={[{ value: "", name: t("Not set") }, ...options, ...(now && !options.some((o) => o.value === now) ? [{ value: now, name: members.get(now)?.name ?? now }] : [])]} />
  );
  switch (f.type) {
    case "flag":
      return of([
        { value: "true", name: t("Yes") },
        { value: "false", name: t("No") },
      ]);
    case "choice":
      return of((f.options ?? []).map((o) => ({ value: o, name: o })));
    case "member":
      // The list has to be there first: a choice that comes later would not be the chosen one.
      return members.size > 0 && of([...members.values()].filter((m) => m.active).map((m) => ({ value: m.id, name: m.name })));
    default:
      return <TextField name={nameOf(f)} label={f.name} type={f.type} fractions={f.type === "number"} defaultValue={now} />;
  }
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
      {(p.flow?.fields.length ?? 0) > 0 && (
        <div className="side-by-side">
          {p.flow?.fields.map((f) => (
            <OwnField key={f.id} field={f} now={(x?.fields as Fields | undefined)?.[f.id]} />
          ))}
        </div>
      )}
      <TextField name="labels" label={t("Labels")} hint={t("Separated by commas.")} defaultValue={x?.labels.join(", ") ?? ""} />
    </>
  );
}
