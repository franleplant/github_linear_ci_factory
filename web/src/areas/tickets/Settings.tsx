// How a team works: everything in its workflow, one part at a time.
import { X } from "lucide-react";
import { type ReactNode, useState } from "react";
import { Link } from "react-router";
import { org } from "../../api/client";
import type { Category, FieldDef, FieldType, Proof, Target } from "../../api/ops.gen";
import { list, plural, t } from "../../text";
import { CheckField, Facts, FormButton, Section, SelectField, StatusMark, TextField } from "../../ui";
import { categories, priorities, useFlow } from "./state";
import { requirable, requiredNames } from "./fields";
import type { Flow } from "./types";

const all = (form: FormData, name: string): string[] => form.getAll(name).map((x) => String(x).trim());
const hours = (text: string | undefined): number | null => (text ? Number(text) : null);
/** A permanent identifier for something that has only a name so far. */
const named = (name: string, taken: string[]): string => {
  const base = name.toLowerCase().normalize("NFKD").replace(/[^a-z0-9]+/g, "_").replace(/^_+|_+$/g, "") || "own";
  for (let n = 1; ; n++) {
    const id = n === 1 ? base : `${base}_${n}`;
    if (!taken.includes(id)) return id;
  }
};
const identified = (form: FormData): { id: string; name: string }[] => {
  const [ids, names] = [all(form, "id"), all(form, "name")];
  const taken = ids.filter(Boolean);
  return names.map((name, i) => {
    const id = ids[i] || named(name, taken);
    taken.push(id);
    return { id, name };
  });
};

/** Several of the same kind, which can be added and taken out. */
function Lines<T>(p: { rows: T[]; blank: T; add: string; remove: (n: number) => string; children: (row: T, n: number) => ReactNode }) {
  const [rows, setRows] = useState(p.rows.map((row, key) => ({ row, key })));
  return (
    <div className="tickets-lines">
      {rows.map(({ row, key }, i) => (
        <div key={key} className="milestone-row" role="group" aria-label={t("Number {n}", { n: i + 1 })}>
          {p.children(row, i + 1)}
          <button type="button" className="icon-button" aria-label={p.remove(i + 1)} onClick={() => setRows(rows.filter((r) => r.key !== key))}>
            <X aria-hidden="true" />
          </button>
        </div>
      ))}
      <button type="button" className="button" onClick={() => setRows([...rows, { row: p.blank, key: Math.max(-1, ...rows.map((r) => r.key)) + 1 }])}>
        {p.add}
      </button>
    </div>
  );
}

function Change(p: { flow: Flow; label: string; change: (form: FormData) => Partial<Omit<Flow, "version">>; children: ReactNode }) {
  const { version, ...set } = p.flow;
  return (
    <FormButton op="teams.set_workflow" label={p.label} submit={t("Save")} editing={{ subject: `team:${set.team}`, version }} input={(form) => ({ ...set, ...p.change(form) })}>
      {p.children}
    </FormButton>
  );
}

const types: [FieldType, string][] = [
  ["text", t("Text")],
  ["number", t("Number")],
  ["flag", t("Yes or no")],
  ["date", t("Date")],
  ["choice", t("One of a few")],
  ["member", t("Member")],
];
const options = (of: [string, string][]) => of.map(([value, name]) => ({ value, name }));

function Statuses(p: { flow: Flow }) {
  const { statuses } = p.flow;
  const kinds = options(Object.entries(categories).map(([id, c]) => [id, c.name]));
  return (
    <Section
      title={t("Statuses")}
      actions={
        <Change
          flow={p.flow}
          label={t("Change statuses")}
          change={(form) => {
            const kind = all(form, "category") as Category[];
            return { statuses: identified(form).map((x, i) => ({ ...x, category: kind[i] ?? "backlog" })) };
          }}
        >
          <p className="muted">{t("Each kind keeps at least one status. The first of a kind is the one that tickets get by themselves.")}</p>
          <Lines rows={statuses} blank={{ id: "", name: "", category: "in_progress" as Category }} add={t("Add a status")} remove={(n) => t("Remove status {n}", { n })}>
            {(s, n) => (
              <>
                <input type="hidden" name="id" value={s.id} />
                <TextField name="name" label={t("Status {n}", { n })} required maxLength={50} defaultValue={s.name} />
                <SelectField name="category" label={t("Kind")} options={kinds} defaultValue={s.category} />
              </>
            )}
          </Lines>
        </Change>
      }
    >
      <ul className="chosen">
        {statuses.map((s) => (
          <li key={s.id}>
            <StatusMark mark={categories[s.category].mark}>{t(s.name)}</StatusMark>
          </li>
        ))}
      </ul>
    </Section>
  );
}

function TypesAndFields(p: { flow: Flow }) {
  const { flow } = p;
  return (
    <Section
      title={t("Types and fields")}
      actions={
        <span className="look-end">
          <Change flow={flow} label={t("Change types")} change={(form) => ({ types: identified(form).map((x) => ({ ...flow.types.find((k) => k.id === x.id), ...x })) })}>
            <Lines rows={flow.types} blank={{ id: "", name: "" }} add={t("Add a type")} remove={(n) => t("Remove type {n}", { n })}>
              {(x, n) => (
                <>
                  <input type="hidden" name="id" value={x.id} />
                  <TextField name="name" label={t("Type {n}", { n })} required maxLength={50} defaultValue={x.name} />
                </>
              )}
            </Lines>
          </Change>
          <Change
            flow={flow}
            label={t("Change fields")}
            change={(form) => {
              const [type, choices] = [all(form, "type") as FieldType[], all(form, "options")];
              return { fields: identified(form).map((x, i): FieldDef => ({ ...x, type: type[i] ?? "text", options: (choices[i] ?? "").split(",").map((o) => o.trim()).filter(Boolean) })) };
            }}
          >
            <Lines rows={flow.fields} blank={{ id: "", name: "", type: "text" as FieldType, options: [] as string[] }} add={t("Add a field")} remove={(n) => t("Remove field {n}", { n })}>
              {(x, n) => (
                <>
                  <input type="hidden" name="id" value={x.id} />
                  <TextField name="name" label={t("Field {n}", { n })} required maxLength={50} defaultValue={x.name} />
                  <SelectField name="type" label={t("Holds")} options={options(types)} defaultValue={x.type} />
                  <TextField name="options" label={t("Choices")} defaultValue={(x.options ?? []).join(", ")} />
                </>
              )}
            </Lines>
            <p className="muted small">{t("Choices are for a field that is one of a few, separated by commas.")}</p>
          </Change>
        </span>
      }
    >
      <Facts
        facts={[
          [t("Types"), <bdi key="types">{list(flow.types.map((x) => t(x.name)))}</bdi>],
          [t("Fields of its own"), flow.fields.length ? <bdi key="fields">{list(flow.fields.map((x) => x.name))}</bdi> : t("None")],
        ]}
      />
    </Section>
  );
}

/** What a new ticket of each type starts with, and what has to be filled in (TKT-18). */
function TypeTemplates(p: { flow: Flow }) {
  const { flow } = p;
  const begun = flow.types.filter((k) => k.description || (k.criteria ?? []).length + requiredNames(flow, k).length > 0).length;
  const fields = [...requirable, ...flow.fields.map((f): [string, string] => [`fields.${f.id}`, f.name])];
  return (
    <Section title={t("What each type starts with")} folded note={begun === 0 ? t("nothing yet") : t("{n} of {all} set up", { n: begun, all: flow.types.length })}>
      <p className="muted">{t("A new ticket starts with this text, and cannot be created before what is required is filled in. From outside it can, and waits in triage until someone does.")}</p>
      <ul className="type-templates">
        {flow.types.map((k) => {
          const needs = requiredNames(flow, k);
          return (
            <li key={k.id}>
              <strong>
                <bdi>{t(k.name)}</bdi>
              </strong>
              <span className="muted">
                {needs.length > 0 ? t("Has to be filled in: {fields}", { fields: list(needs) }) : k.description || (k.criteria ?? []).length > 0 ? t("Has a text to start with") : t("Starts empty")}
              </span>
              <Change
                flow={flow}
                label={t("Set up {type}", { type: t(k.name) })}
                change={(form) => {
                  const criteria = String(form.get("criteria") ?? "").split("\n").map((c) => c.trim()).filter(Boolean);
                  const set = { description: String(form.get("description") ?? "").trim(), criteria, required: all(form, "required") };
                  return { types: flow.types.map((x) => (x.id === k.id ? { ...x, ...set } : x)) };
                }}
              >
                <TextField name="description" label={t("The description starts with")} hint={t("Such as headings for what you want to know.")} rows={6} defaultValue={k.description ?? ""} />
                <TextField name="criteria" label={t("Acceptance criteria")} hint={t("One on each line.")} rows={3} defaultValue={(k.criteria ?? []).join("\n")} />
                <fieldset className="type-required">
                  <legend>{t("Has to be filled in")}</legend>
                  {fields.map(([id, name]) => (
                    <label key={id}>
                      <input type="checkbox" name="required" value={id} defaultChecked={(k.required ?? []).includes(id)} /> <bdi>{name}</bdi>
                    </label>
                  ))}
                </fieldset>
              </Change>
            </li>
          );
        })}
      </ul>
    </Section>
  );
}

const proofs: [Proof, string][] = [
  ["none", t("Nothing")],
  ["supported", t("Evidence that supports each")],
  ["accepted", t("Evidence that someone independent accepted")],
];
const yes = (x: boolean): string => (x ? t("Yes") : t("No"));
const after = (n: number | null, one: (n: number) => string): string => (n == null ? t("Never") : one(n));

function Automatic(p: { flow: Flow }) {
  const { flow } = p;
  const minutes = (n: number) => plural(n, { one: "1 minute", other: "{n} minutes" });
  const text = (name: string, label: string, hint: string, now: number | null) => <TextField name={name} label={label} hint={hint} type="number" defaultValue={now?.toString() ?? ""} />;
  return (
    <Section
      title={t("What happens by itself")}
      actions={
        <Change
          flow={flow}
          label={t("Change what happens")}
          change={(form) => {
            const [agent, person, review, compact] = ["agent", "person", "review", "compact"].map((n) => hours(String(form.get(n) ?? "")));
            const on = (name: string) => form.get(name) !== null;
            return {
              agent_minutes: agent ?? 30,
              person_minutes: person ?? null,
              review_hours: review ?? null,
              compact_days: compact ?? null,
              proof: String(form.get("proof")) as Proof,
              review_on_open: on("review_on_open"),
              complete_on_merge: on("complete_on_merge"),
              reopen_on_revert: on("reopen_on_revert"),
            };
          }}
        >
          <CheckField name="review_on_open" label={t("Opening a pull request that closes a ticket puts it in review")} defaultChecked={flow.review_on_open} />
          <CheckField name="complete_on_merge" label={t("A ticket is done once its pull requests merged and nothing is missing")} defaultChecked={flow.complete_on_merge} />
          <CheckField name="reopen_on_revert" label={t("Reverting a change opens its tickets again")} defaultChecked={flow.reopen_on_revert} />
          <SelectField name="proof" label={t("What acceptance criteria need")} options={options(proofs)} defaultValue={flow.proof} />
          {text("agent", t("Minutes an agent holds a ticket"), t("Without a sign of life. Then someone else can take it."), flow.agent_minutes)}
          {text("person", t("Minutes a person holds a ticket"), t("Leave it empty for as long as they want."), flow.person_minutes)}
          {text("review", t("Hours a review may take"), t("Tickets whose pull request waits longer are flagged. Leave it empty for never."), flow.review_hours)}
          {text("compact", t("Days until closed tickets are summarized"), t("The original stays available. Leave it empty for never."), flow.compact_days)}
        </Change>
      }
    >
      <Facts
        facts={[
          [t("In review when a pull request opens"), yes(flow.review_on_open)],
          [t("Done when everything merged"), yes(flow.complete_on_merge)],
          [t("Open again after a revert"), yes(flow.reopen_on_revert)],
          [t("Criteria need"), proofs.find(([id]) => id === flow.proof)?.[1] ?? flow.proof],
          [t("An agent's hold ends after"), minutes(flow.agent_minutes)],
          [t("A person's hold ends after"), after(flow.person_minutes, minutes)],
          [t("Reviews are flagged after"), after(flow.review_hours, (n) => plural(n, { one: "1 hour", other: "{n} hours" }))],
          [t("Closed tickets are summarized after"), after(flow.compact_days, (n) => plural(n, { one: "1 day", other: "{n} days" }))],
        ]}
      />
    </Section>
  );
}

function Targets(p: { flow: Flow }) {
  const { flow } = p;
  const urgent = options(priorities.map((name, i) => [String(i), i === 0 ? t("Only urgent") : i === 4 ? t("Every priority") : t("{name} and above", { name })]));
  const kinds = options([["", t("Every type")], ...flow.types.map((x) => [x.id, t(x.name)] as [string, string])]);
  const say = (x: Target): string =>
    list([
      ...(x.answer_hours ? [plural(x.answer_hours, { one: "answered in 1 hour", other: "answered in {n} hours" })] : []),
      ...(x.resolve_hours ? [plural(x.resolve_hours, { one: "finished in 1 hour", other: "finished in {n} hours" })] : []),
    ]);
  return (
    <Section
      title={t("Response targets")}
      actions={
        <Change
          flow={flow}
          label={t("Change targets")}
          change={(form) => {
            const [priority, kind, label, answer, resolve] = ["priority", "kind", "label", "answer", "resolve"].map((n) => all(form, n)) as [string[], string[], string[], string[], string[]];
            return {
              targets: all(form, "name").map((name, i) => ({ name, priority: Number(priority[i]), kind: kind[i] || null, label: label[i] || null, answer_hours: hours(answer[i]), resolve_hours: hours(resolve[i]) })),
            };
          }}
        >
          <p className="muted">{t("The first target that fits a ticket counts. A ticket is flagged once three quarters of its time are over.")}</p>
          <Lines rows={flow.targets} blank={{ name: "", priority: 0 } as Target} add={t("Add a target")} remove={(n) => t("Remove target {n}", { n })}>
            {(x, n) => (
              <>
                <TextField name="name" label={t("Target {n}", { n })} required maxLength={100} defaultValue={x.name} />
                <SelectField name="priority" label={t("Priority")} options={urgent} defaultValue={String(x.priority ?? 4)} />
                <SelectField name="kind" label={t("Type")} options={kinds} defaultValue={x.kind ?? ""} />
                <TextField name="label" label={t("Label")} defaultValue={x.label ?? ""} />
                <TextField name="answer" label={t("Hours to answer")} type="number" defaultValue={x.answer_hours?.toString() ?? ""} />
                <TextField name="resolve" label={t("Hours to finish")} type="number" defaultValue={x.resolve_hours?.toString() ?? ""} />
              </>
            )}
          </Lines>
        </Change>
      }
    >
      {flow.targets.length ? (
        <Facts facts={flow.targets.map((x) => [x.name, say(x)])} />
      ) : (
        <p className="muted">{t("None. With a target, tickets are flagged before someone waits too long for an answer.")}</p>
      )}
    </Section>
  );
}

function Outside(p: { flow: Flow }) {
  const { flow } = p;
  const { intake, team } = flow;
  return (
    <Section
      title={t("From outside")}
      actions={
        <Change
          flow={flow}
          label={t("Change public form")}
          change={(form) => ({ intake: { form: form.get("open") !== null, introduction: String(form.get("introduction")), email: String(form.get("email")).trim() || null } })}
        >
          <CheckField name="open" label={t("Anyone can send a ticket through the public form")} hint={t("They do not need an account. What they send waits in triage.")} defaultChecked={intake?.form ?? false} />
          <TextField name="introduction" label={t("Introduction")} hint={t("Shown above the form.")} rows={3} defaultValue={intake?.introduction ?? ""} />
          <TextField name="email" label={t("Email address")} hint={t("Email to this address becomes a ticket, once your mail server passes it on.")} type="email" defaultValue={intake?.email ?? ""} />
        </Change>
      }
    >
      <Facts
        facts={[
          [t("Public form"), intake?.form ? <Link key="form" to={`/send/${team}`} className="mono">{`/${org()}/send/${team}`}</Link> : t("Closed")],
          [t("Email address"), intake?.email ? <bdi key="email">{intake.email}</bdi> : t("None")],
        ]}
      />
    </Section>
  );
}

export function TeamSettings(p: { team: string }) {
  const flow = useFlow(p.team);
  if (!flow) return null;
  return (
    <div className="settings">
      <Statuses flow={flow} />
      <TypesAndFields flow={flow} />
      <TypeTemplates flow={flow} />
      <Automatic flow={flow} />
      <Targets flow={flow} />
      <Outside flow={flow} />
      <p className="muted">
        <Link to={`/plans/cycles/${p.team}`}>{t("Cycles are set up with the plans")}</Link>
      </p>
    </div>
  );
}
