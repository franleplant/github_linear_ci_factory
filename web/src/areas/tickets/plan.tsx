// Tickets that do not exist yet: how a proposal or a template shows and edits them.
import { ArrowDown, ArrowUp, Plus, X } from "lucide-react";
import { useState } from "react";
import type { Change, LinkIn, NewTicket } from "../../api/ops.gen";
import { list, plural, t } from "../../text";
import { Picker, Said, Tag, TextField } from "../../ui";
import { priorities } from "./state";

/** One ticket to create. `key` is what the others call it. */
export type Step = { key: string; ticket: NewTicket; after: string[]; under: string | undefined };

/** The tickets among the changes, each with what it waits on and is a part of. */
export function stepsOf(changes: Change[]): Step[] {
  const taken = new Set(changes.flatMap((c) => ("create" in c && c.create.name ? [c.create.name] : [])));
  let n = 0;
  const next = (): string => {
    do n += 1;
    while (taken.has(`t${n}`));
    return `t${n}`;
  };
  const inside = (id: string): boolean => id.startsWith("$");
  const steps = changes.flatMap((c): Step[] => {
    if (!("create" in c)) return [];
    const { blocked_by = [], parent, ...rest } = c.create;
    const outside = blocked_by.filter((b) => !inside(b));
    return [
      {
        key: c.create.name ?? next(),
        ticket: { ...rest, ...(outside.length ? { blocked_by: outside } : {}), ...(parent && !inside(parent) ? { parent } : {}) },
        after: blocked_by.filter(inside).map((b) => b.slice(1)),
        under: parent && inside(parent) ? parent.slice(1) : undefined,
      },
    ];
  });
  for (const c of changes) {
    if (!("link" in c)) continue;
    const { ticket, kind, other } = c.link;
    const step = steps.find((s) => `$${s.key}` === ticket);
    if (!step || !inside(other)) continue;
    if (kind === "blocked_by") step.after.push(other.slice(1));
    if (kind === "child_of") step.under = other.slice(1);
  }
  return steps;
}

/** Links come after all the tickets, so the order they are shown in is free. */
export function changesOf(steps: Step[]): Change[] {
  const link = (s: Step, kind: LinkIn["kind"], other: string): Change => ({ link: { ticket: `$${s.key}`, kind, other: `$${other}` } });
  return [
    ...steps.map((s): Change => ({ create: { ...s.ticket, name: s.key } })),
    ...steps.flatMap((s) => [...(s.under ? [link(s, "child_of", s.under)] : []), ...s.after.map((o) => link(s, "blocked_by", o))]),
  ];
}

export function PlanView(p: { steps: Step[] }) {
  const at = (key: string): string => String(p.steps.findIndex((s) => s.key === key) + 1);
  return (
    <ol className="plan">
      {p.steps.map((s) => (
        <li key={s.key}>
          <h3 dir="auto">{s.ticket.title}</h3>
          <p className="ticket-meta muted small">
            {s.after.length > 0 && <span>{t("After {numbers}", { numbers: list(s.after.map(at)) })}</span>}
            {s.under && <span>{t("Part of {number}", { number: at(s.under) })}</span>}
            {(s.ticket.criteria?.length ?? 0) > 0 && <span>{plural(s.ticket.criteria?.length ?? 0, { one: "{n} acceptance criterion", other: "{n} acceptance criteria" })}</span>}
            {s.ticket.priority != null && s.ticket.priority !== 2 && <Tag>{priorities[s.ticket.priority]}</Tag>}
          </p>
          {s.ticket.description && <Said text={s.ticket.description} />}
        </li>
      ))}
    </ol>
  );
}

const field = (s: Step, name: string): string => `${s.key}:${name}`;
/** What was typed into the fields that `PlanFields` shows. */
export function typed(steps: Step[], form: FormData): Change[] {
  return changesOf(
    steps.map((s) => ({
      ...s,
      ticket: {
        ...s.ticket,
        title: String(form.get(field(s, "title")) ?? s.ticket.title),
        description: String(form.get(field(s, "description")) ?? ""),
        criteria: String(form.get(field(s, "criteria")) ?? "")
          .split("\n")
          .map((x) => x.trim())
          .filter(Boolean),
      },
    })),
  );
}
const blank = (steps: Step[]): Step => {
  let n = steps.length + 1;
  while (steps.some((s) => s.key === `t${n}`)) n += 1;
  return { key: `t${n}`, ticket: { title: "" }, after: [], under: undefined };
};
export function usePlan(changes: Change[]): [Step[], (next: Step[]) => void] {
  return useState<Step[]>(() => {
    const steps = stepsOf(changes);
    return steps.length ? steps : [blank([])];
  });
}

/** Fields for each ticket, inside a form. */
export function PlanFields(p: { steps: Step[]; onChange: (next: Step[]) => void }) {
  const { steps, onChange } = p;
  const set = (key: string, change: Partial<Step>) => onChange(steps.map((s) => (s.key === key ? { ...s, ...change } : s)));
  const drop = (key: string) =>
    onChange(steps.filter((s) => s.key !== key).map((s) => ({ ...s, after: s.after.filter((a) => a !== key), under: s.under === key ? undefined : s.under })));
  const swap = (i: number, by: number) => {
    const next = [...steps];
    const [one] = next.splice(i, 1);
    if (one) next.splice(i + by, 0, one);
    onChange(next);
  };
  const called = (key: string): string => t("Ticket {number}", { number: steps.findIndex((s) => s.key === key) + 1 });
  return (
    <div className="plan-fields" data-own-state>
      {steps.map((s, i) => (
        <fieldset key={s.key}>
          <legend>{called(s.key)}</legend>
          <div className="plan-tools">
            {i > 0 && (
              <button type="button" className="icon-button" aria-label={t("Move {ticket} up", { ticket: called(s.key) })} onClick={() => swap(i, -1)}>
                <ArrowUp aria-hidden="true" />
              </button>
            )}
            {i < steps.length - 1 && (
              <button type="button" className="icon-button" aria-label={t("Move {ticket} down", { ticket: called(s.key) })} onClick={() => swap(i, 1)}>
                <ArrowDown aria-hidden="true" />
              </button>
            )}
            {steps.length > 1 && (
              <button type="button" className="icon-button" aria-label={t("Remove {ticket}", { ticket: called(s.key) })} onClick={() => drop(s.key)}>
                <X aria-hidden="true" />
              </button>
            )}
          </div>
          <TextField name={field(s, "title")} label={t("Title")} required maxLength={500} defaultValue={s.ticket.title} />
          <TextField name={field(s, "description")} label={t("Description")} rows={2} defaultValue={s.ticket.description ?? ""} />
          <TextField name={field(s, "criteria")} label={t("Acceptance criteria")} rows={2} defaultValue={s.ticket.criteria?.join("\n") ?? ""} />
          {steps.length > 1 && (
            <Picker
              label={t("Waits on")}
              options={steps.filter((o) => o.key !== s.key && !s.after.includes(o.key)).map((o) => ({ value: o.key, name: called(o.key), note: o.ticket.title }))}
              onPick={(key) => set(s.key, { after: [...s.after, key] })}
            />
          )}
          {s.after.length > 0 && (
            <ul className="chosen">
              {s.after.map((a) => (
                <li key={a}>
                  {called(a)}
                  <button type="button" className="icon-button" aria-label={t("Do not wait on {ticket}", { ticket: called(a) })} onClick={() => set(s.key, { after: s.after.filter((x) => x !== a) })}>
                    <X aria-hidden="true" />
                  </button>
                </li>
              ))}
            </ul>
          )}
        </fieldset>
      ))}
      <button type="button" className="button" onClick={() => onChange([...steps, blank(steps)])}>
        <Plus aria-hidden="true" />
        {t("Add another ticket")}
      </button>
    </div>
  );
}
