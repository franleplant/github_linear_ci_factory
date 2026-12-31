// The fields of a ticket, for adding and for editing one.
import { type ReactNode, useRef, useState } from "react";
import type { FieldDef, TypeDef } from "../../api/ops.gen";
import type { Flow, Ops, Ticket } from "./types";
import { t } from "../../text";
import { type Option, SelectField, TextField, useMembers, usePrefs } from "../../ui";
import { LikeIt } from "./Like";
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
    needs: words(form, "needs"),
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
function OwnField(p: { field: FieldDef; now: unknown; required: boolean }) {
  const { field: f } = p;
  const members = useMembers();
  const now = p.now == null ? "" : String(p.now);
  const of = (options: Option[]) => (
    // What it says now can be a choice that was taken away since. It stays until someone changes it.
    <SelectField name={nameOf(f)} label={f.name} required={p.required} defaultValue={now} options={[{ value: "", name: t("Not set") }, ...options, ...(now && !options.some((o) => o.value === now) ? [{ value: now, name: members.get(now)?.name ?? now }] : [])]} />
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
      return <TextField name={nameOf(f)} label={f.name} required={p.required} type={f.type} fractions={f.type === "number"} defaultValue={now} />;
  }
}

/** What a type of ticket can require, apart from the team's own fields. */
export const requirable: [string, string][] = [
  ["description", t("Description")],
  ["criteria", t("Acceptance criteria")],
  ["labels", t("Labels")],
  ["estimate", t("Estimate")],
  ["due", t("Due")],
];
export const requiredNames = (flow: Flow, of: TypeDef): string[] =>
  (of.required ?? []).map((id) => requirable.find(([r]) => r === id)?.[1] ?? flow.fields.find((f) => `fields.${f.id}` === id)?.name ?? id);

/** Few set these on something new, so there they wait for a click. */
export function Seldom(p: { title: string; open: boolean; children: ReactNode }) {
  return (
    <details className="seldom" open={p.open}>
      <summary>{p.title}</summary>
      <div>{p.children}</div>
    </details>
  );
}
export function TicketFields(p: { flow: Flow | undefined; ticket?: Ticket; /** For someone who only wants to say what they need: no more than a team asks for. */ brief?: boolean }) {
  const x = p.ticket;
  const types = p.flow?.types ?? [];
  const [kind, setKind] = useState(x?.type ?? types[0]?.id ?? "task");
  const now = types.find((k) => k.id === kind);
  const { full } = usePrefs();
  const seldom = ["due", "estimate", "labels", ...(p.flow?.fields ?? []).map((f) => `fields.${f.id}`)];
  const around = useRef<HTMLDivElement>(null);
  // Another type starts with another text, as long as nobody typed their own.
  const change = (id: string) => {
    const next = types.find((k) => k.id === id);
    const swap = (name: string, was: string, to: string) => {
      const field = around.current?.querySelector<HTMLTextAreaElement>(`textarea[name="${name}"]`);
      if (field && (field.value.trim() === "" || field.value.trim() === was.trim())) field.value = to;
    };
    if (!x) {
      swap("description", now?.description ?? "", next?.description ?? "");
      swap("criteria", (now?.criteria ?? []).join("\n"), (next?.criteria ?? []).join("\n"));
    }
    setKind(id);
  };
  // One that is there can be edited without it, because what a type needs can change later.
  const must = (id: string): boolean => !x && (now?.required ?? []).includes(id);
  const criteria = (
    <TextField
      name="criteria"
      label={t("Acceptance criteria")}
      required={must("criteria")}
      hint={t("What has to be true for this to be done, one on each line. Evidence is asked for each.")}
      rows={3}
      defaultValue={(x ? x.criteria.map((c) => c.text) : (now?.criteria ?? [])).join("\n")}
    />
  );
  return (
    <div className="ticket-fields" ref={around}>
      <TextField name="title" label={p.brief ? t("What do you need?") : t("Title")} required maxLength={500} autoFocus defaultValue={x?.title ?? ""} />
      {!x && <LikeIt />}
      <TextField name="description" label={t("Description")} required={must("description")} rows={5} defaultValue={x?.description ?? now?.description ?? ""} />
      {!p.brief && criteria}
      <Seldom title={p.brief ? t("Acceptance criteria, priority, type, date and labels") : t("Priority, type, date and labels")} open={x !== undefined || full || seldom.some(must) || (p.brief === true && must("criteria"))}>
      {p.brief && criteria}
      <div className="side-by-side">
        <SelectField name="priority" label={t("Priority")} defaultValue={String(x?.priority ?? 2)} options={priorities.map((name, i) => ({ value: String(i), name }))} />
        <SelectField name="type" label={t("Type")} onChange={change} defaultValue={kind} options={(p.flow?.types ?? [{ id: "task", name: t("Task") }]).map((k) => ({ value: k.id, name: t(k.name) }))} />
        <TextField name="due" label={t("Due")} required={must("due")} type="date" defaultValue={x?.due ?? ""} />
        <TextField name="estimate" label={t("Estimate")} required={must("estimate")} type="number" defaultValue={x?.estimate?.toString() ?? ""} />
      </div>
      {(p.flow?.fields.length ?? 0) > 0 && (
        <div className="side-by-side">
          {p.flow?.fields.map((f) => (
            <OwnField key={f.id} field={f} required={must(`fields.${f.id}`)} now={(x?.fields as Fields | undefined)?.[f.id]} />
          ))}
        </div>
      )}
      <TextField name="labels" label={t("Labels")} required={must("labels")} hint={t("Separated by commas.")} defaultValue={x?.labels.join(", ") ?? ""} />
      <TextField name="needs" label={t("Skills needed")} hint={t("Separated by commas. Only agents that have these skills get it by themselves.")} defaultValue={x?.needs?.join(", ") ?? ""} />
      </Seldom>
    </div>
  );
}
