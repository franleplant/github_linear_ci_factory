// The fields of a project, for adding and for editing one.
import { X } from "lucide-react";
import { useState } from "react";
import { useAll, useRead } from "../../api/client";
import type { Milestone, Ops, Project } from "../../api/ops.gen";
import { t } from "../../text";
import { Picker, SelectField, TextField, useMembers, usePrefs } from "../../ui";
import { Seldom } from "../tickets/fields";

const text = (form: FormData, name: string): string => String(form.get(name) ?? "").trim();
const all = (form: FormData, name: string): string[] => form.getAll(name).map(String).filter(Boolean);

type Fields = Omit<Ops["projects.edit"]["input"], "project" | "clear" | "name" | "teams"> & { name: string; teams: string[] };
export function fieldsOf(form: FormData): Fields {
  const [ids, names, dates] = ["milestone-id", "milestone-name", "milestone-date"].map((n) => form.getAll(n).map(String)) as [string[], string[], string[]];
  const milestones: Milestone[] = names.flatMap((name, i) => (name.trim() ? [{ id: ids[i] ?? "", name: name.trim(), date: dates[i] || null }] : []));
  const given = (name: "lead" | "start" | "target" | "initiative") => (text(form, name) ? { [name]: text(form, name) } : {});
  return {
    name: text(form, "name"),
    goal: String(form.get("goal") ?? ""),
    teams: all(form, "team"),
    ...given("lead"),
    ...given("start"),
    ...given("target"),
    ...given("initiative"),
    after: all(form, "after"),
    milestones,
  };
}
export const cleared = (form: FormData): string[] => ["lead", "start", "target", "initiative"].filter((n) => !text(form, n));

/** Several of many: what was chosen can be taken out again, and more can be found by typing. */
function Several(p: { field: string; label: string; options: { value: string; name: string }[]; chosen: string[] }) {
  const [chosen, setChosen] = useState(p.chosen);
  const nameOf = (value: string): string => p.options.find((o) => o.value === value)?.name ?? value;
  return (
    <div className="several">
      <Picker label={p.label} options={p.options.filter((o) => !chosen.includes(o.value))} onPick={(v) => setChosen([...chosen, v])} />
      {chosen.length > 0 && (
        <ul className="chosen">
          {chosen.map((v) => (
            <li key={v}>
              <input type="hidden" name={p.field} value={v} />
              <bdi>{nameOf(v)}</bdi>
              <button type="button" className="icon-button" aria-label={t("Remove {name}", { name: nameOf(v) })} onClick={() => setChosen(chosen.filter((x) => x !== v))}>
                <X aria-hidden="true" />
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

function Milestones(p: { milestones: Milestone[] }) {
  const [rows, setRows] = useState(p.milestones.map((m, i) => ({ ...m, key: i })));
  return (
    <fieldset className="milestone-fields">
      <legend>{t("Milestones")}</legend>
      {rows.map((m, i) => (
        <div key={m.key} className="milestone-row">
          <input type="hidden" name="milestone-id" value={m.id ?? ""} />
          <TextField name="milestone-name" label={t("Milestone {n}", { n: i + 1 })} defaultValue={m.name} maxLength={200} required />
          <TextField name="milestone-date" label={t("Date")} type="date" defaultValue={m.date ?? ""} />
          <button type="button" className="icon-button" aria-label={t("Remove milestone {n}", { n: i + 1 })} onClick={() => setRows(rows.filter((r) => r !== m))}>
            <X aria-hidden="true" />
          </button>
        </div>
      ))}
      <button type="button" className="button" onClick={() => setRows([...rows, { id: "", name: "", date: null, key: Math.max(-1, ...rows.map((r) => r.key)) + 1 }])}>
        {t("Add a milestone")}
      </button>
    </fieldset>
  );
}

/** The teams whose plans you may change, and those already chosen. */
export const useTeams = (chosen: string[] = []): { value: string; name: string }[] =>
  (useAll("access.teams", {}).data?.items ?? [])
    .map((x) => ({ value: x.scope.slice("team:".length), name: x.name, may: x.access !== "read" }))
    .filter((x) => x.may || chosen.includes(x.value));

export function ProjectFields(p: { project?: Project }) {
  const x = p.project;
  const teams = useTeams(x?.teams);
  const members = [...useMembers().values()].filter((m) => m.active);
  const lanes = useRead("initiatives.roadmap", {}).data ?? [];
  const goals = lanes.flatMap((l) => (l.initiative ? [{ value: l.initiative.id, name: l.initiative.name }] : []));
  const others = lanes.flatMap((l) => l.projects.map((s) => ({ value: s.project.id, name: s.project.name }))).filter((o) => o.value !== x?.id);
  const none = { value: "", name: t("None") };
  const { full } = usePrefs();
  // The only team there is needs no choosing.
  const first = teams.length === 1 ? teams[0]?.value : undefined;
  return (
    <>
      <TextField name="name" label={t("Name")} required autoFocus maxLength={200} defaultValue={x?.name ?? ""} />
      <TextField name="goal" label={t("Goal")} hint={t("What is true when it is done.")} rows={3} defaultValue={x?.goal ?? ""} />
      <Several key={first} field="team" label={t("Teams")} options={teams} chosen={x?.teams ?? (first ? [first] : [])} />
      <Seldom title={t("Lead, dates, milestones and what comes before")} open={x !== undefined || full}>
        <div className="side-by-side">
          <SelectField key={`lead ${members.length}`} name="lead" label={t("Lead")} defaultValue={x?.lead ?? ""} options={[none, ...members.map((m) => ({ value: m.id, name: m.name }))]} />
          <TextField name="start" label={t("Start")} type="date" defaultValue={x?.start ?? ""} />
          <TextField name="target" label={t("Target date")} type="date" defaultValue={x?.target ?? ""} />
          {goals.length > 0 && <SelectField key={`goal ${goals.length}`} name="initiative" label={t("Part of the goal")} defaultValue={x?.initiative ?? ""} options={[none, ...goals]} />}
        </div>
        {others.length > 0 && <Several field="after" label={t("Has to come after")} options={others} chosen={x?.after ?? []} />}
        <Milestones milestones={x?.milestones ?? []} />
      </Seldom>
    </>
  );
}
