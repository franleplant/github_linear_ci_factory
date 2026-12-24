// Which workflows may publish what they read in a restricted place, and where (FAC-27).
import { useState } from "react";
import { useAll, useRead } from "../api/client";
import type { LevelName, Scope } from "../api/ops.gen";
import { t } from "../text";
import { Act } from "./act";
import { FormButton, Picker, SelectField } from "./form";
import { Row, Rows } from "./list";
import { Section } from "./page";
import { Loaded } from "./states";
import { Time } from "./time";
import { By } from "./who";

const OUTSIDE = "outside";

/** Teams and repositories to choose from, by name. With `manage`, only those that you manage. */
export function usePlaces(manage = false): { value: Scope; name: string; note: string }[] {
  const may = (x: { access: LevelName }) => !manage || x.access === "manage";
  const teams = (useAll("access.teams", {}).data?.items ?? []).filter(may);
  const repos = (useAll("code.repositories", {}).data?.items ?? []).filter(may);
  return [
    ...teams.map((x) => ({ value: x.scope, name: x.name, note: t("Team") })),
    ...repos.map((r) => ({ value: `repo:${r.id}`, name: r.name, note: t("Repository") })),
  ];
}

function Choose(p: { from: Scope }) {
  const places = usePlaces();
  const [home, setHome] = useState<Scope>("org");
  const workflows = useAll("workflows.list", { place: home }).data?.items ?? [];
  const homes = [{ value: "org", name: t("The organization") }, ...places];
  return (
    <>
      <p className="muted">{t("People who cannot read this place may then learn things from it. Allow only a workflow whose steps you have read.")}</p>
      <SelectField name="home" label={t("Where the workflow belongs")} options={homes} onChange={setHome} />
      <Picker key={home} name="workflow" label={t("Workflow")} required options={workflows.map((w) => ({ value: w.id, name: w.name }))} />
      <SelectField name="to" label={t("Where it may publish")} options={[...places.filter((x) => x.value !== p.from), { value: OUTSIDE, name: t("Services outside Plumbline") }]} />
    </>
  );
}

export function PlacePublishing(p: { place: Scope; restricted: boolean; canManage: boolean }) {
  const read = useRead("workflows.publishing", { from: p.place });
  if (!p.restricted && !read.data?.items.length) return null;
  return (
    <Section
      title={t("Publishing")}
      actions={
        p.canManage && (
          <FormButton op="workflows.allow_publishing" submit={t("Allow")} input={(form) => ({ from: p.place, workflow: String(form.get("workflow")), to: String(form.get("to")) })}>
            <Choose from={p.place} />
          </FormButton>
        )
      }
    >
      <Loaded read={read}>
        {({ items }) => (
          <>
            <p className="muted">{t("What a workflow reads here stays with those who can read it, unless you allow that workflow to publish it.")}</p>
            {items.length > 0 && (
              <Rows label={t("Allowed to publish")}>
                {items.map((x) => {
                  const workflow = x.workflow_name ?? t("A workflow you cannot see");
                  const to = x.to === OUTSIDE ? t("Services outside Plumbline") : (x.to_name ?? t("A place you cannot see"));
                  return (
                    <Row
                      key={`${x.workflow} ${x.to}`}
                      title={workflow}
                      meta={
                        <>
                          {t("may publish to {place}", { place: to })} · <By of={x.by} />{" "}
                          <Time at={x.at} />
                        </>
                      }
                      actions={
                        p.canManage && <Act op="workflows.allow_publishing" input={{ from: p.place, workflow: x.workflow, to: x.to, allowed: false }} label={t("Stop allowing it")} />
                      }
                    />
                  );
                })}
              </Rows>
            )}
          </>
        )}
      </Loaded>
    </Section>
  );
}
