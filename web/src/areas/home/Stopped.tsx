// Agents stopped at what someone gave them, and said why. Giving the same again without a word stops them again, so
// what is different now goes along in the same step: one answer for each reason (ACC-4, FAC-21).
import { type ReactNode, useId, useState } from "react";
import type { NeedAction, Ops, StoppedFor } from "../../api/ops.gen";
import { fromServer, plural, t } from "../../text";
import { Form, Reference, TextField, Who, toast } from "../../ui";

type One = Ops["tickets.give"]["input"];
type Many = Ops["tickets.give_out"]["input"];

/** Why some of them stopped, and room for what has changed since. */
function Reason(p: { of: StoppedFor; name: string }) {
  const { agents, tickets, why } = p.of;
  const id = useId();
  return (
    <fieldset className="stopped-for" aria-labelledby={id}>
      <p id={id} dir="auto">
        {why ?? t("It did not say why.")}
      </p>
      <p className="stopped-who small muted">
        {agents.map((a) => (
          <Who key={a} id={a} />
        ))}
        {tickets.length === 1 ? <Reference subject={`ticket:${tickets[0]}`} plain /> : <span>{plural(tickets.length, { one: "{n} ticket", other: "{n} tickets" })}</span>}
      </p>
      <TextField name={p.name} label={t("What is different now")} maxLength={2000} rows={1} />
    </fieldset>
  );
}

export function StoppedNeed(p: { action: NeedAction; children: ReactNode }) {
  const { op, input, label, stopped = [] } = p.action;
  const [answered, setAnswered] = useState<string[]>([]);
  const said = (form: FormData, name: string) => String(form.get(name) ?? "").trim();
  const submit = label ? fromServer(label) : t("Give it again");
  const onDone = () => toast({ text: t("Given again.") });
  if (op === "tickets.give")
    return (
      <div className="home-stopped">
        <Form op="tickets.give" input={(form) => ({ ...(input as One), ...(said(form, "why") ? { why: said(form, "why") } : {}) })} submit={submit} onDone={onDone}>
          <TextField name="why" label={t("What is different now")} maxLength={2000} rows={1} />
        </Form>
        {p.children}
      </div>
    );
  const { to } = input as Many;
  const answers = (form: FormData) => stopped.flatMap((s) => (said(form, `why-${s.tickets[0]}`) ? [{ tickets: s.tickets, what: said(form, `why-${s.tickets[0]}`) }] : []));
  // Whoever has an answer for some of them gives those. The rest would only stop again, and stays here.
  const these = stopped.filter((s) => answered.includes(s.tickets[0] ?? ""));
  const some = these.length > 0 && these.length < stopped.length;
  const count = these.reduce((sum, s) => sum + s.tickets.length, 0);
  return (
    <div
      className="home-stopped"
      onInput={(e) => {
        const form = (e.target as HTMLElement).closest("form");
        if (form) setAnswered(answers(new FormData(form)).flatMap((d) => d.tickets));
      }}
    >
      <Form
        op="tickets.give_out"
        input={(form) => {
          const different_now = answers(form);
          const these = new Set(different_now.flatMap((d) => d.tickets));
          return { to: these.size > 0 ? to.filter((one) => these.has(one.ticket)) : to, different_now };
        }}
        submit={some ? plural(count, { one: "Give {n} ticket again", other: "Give {n} tickets again" }) : submit}
        onDone={onDone}
      >
        {stopped.map((s) => (
          <Reason key={s.tickets[0]} of={s} name={`why-${s.tickets[0]}`} />
        ))}
      </Form>
    </div>
  );
}
