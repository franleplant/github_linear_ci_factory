// Groups of linked tickets that are created again and again (TKT-18).
import { CopyPlus, Pencil } from "lucide-react";
import { useState } from "react";
import { useNavigate, useParams } from "react-router";
import { useAll, useRead } from "../../api/client";
import type { Parameter, Template } from "../../api/ops.gen";
import { plural, t } from "../../text";
import { Act, By, Facts, Form, FormButton, Loaded, Notice, ObjectPage, Page, Row, Rows, Said, Section, Side, TextField, Time } from "../../ui";
import { PlanFields, PlanView, stepsOf, typed, usePlan } from "./plan";
import { TicketRows } from "./state";
import type { Ops } from "./types";

export function Templates(p: { team: string }) {
  const read = useAll("templates.list", { team: p.team });
  return (
    <Loaded read={read}>
      {(r) =>
        r.items.length ? (
          <Rows label={t("Templates")}>
            {r.items.map((x) => (
              <Row
                key={x.id}
                title={x.name}
                to={`/tickets/template/${x.id}`}
                meta={plural(stepsOf(x.changes).length, { one: "{n} ticket", other: "{n} tickets" })}
              />
            ))}
          </Rows>
        ) : (
          <Notice title={t("No templates yet")}>
            <p>{t("A template creates the same linked tickets each time, such as those for a release. Make one here, or save a ticket and its parts as one.")}</p>
          </Notice>
        )
      }
    </Loaded>
  );
}

/** One parameter on each line: its name, and after a colon what it is for. */
const written = (all: Parameter[]): string => all.map((x) => `${x.name}${x.default != null ? ` = ${x.default}` : ""}${x.about ? `: ${x.about}` : ""}`).join("\n");
function parametersOf(text: string): Parameter[] {
  return text
    .split("\n")
    .filter((line) => line.trim())
    .map((line) => {
      const [, name = "", fallback, about = ""] = /^\s*([^:=]+?)\s*(?:=\s*([^:]*?)\s*)?(?::\s*(.*?)\s*)?$/.exec(line) ?? [];
      return { name: name || line.trim(), about, ...(fallback !== undefined ? { default: fallback } : {}) };
    });
}

function TemplateForm(p: { team: string; template?: Ops["templates.get"]["output"]; onDone: (x: Template) => void; onCancel: () => void }) {
  const x = p.template;
  const [steps, setSteps] = usePlan(x?.changes ?? []);
  return (
    <Form
      op="templates.save"
      editing={x && `template:${x.id}`}
      input={(form) => ({
        template: x?.id ?? null,
        team: p.team,
        name: String(form.get("name")),
        about: String(form.get("about") ?? ""),
        parameters: parametersOf(String(form.get("parameters") ?? "")),
        changes: typed(steps, form),
      })}
      onDone={p.onDone}
      onCancel={p.onCancel}
    >
      <TextField name="name" label={t("Name")} required autoFocus maxLength={200} defaultValue={x?.name ?? ""} />
      <TextField name="about" label={t("What it is for")} rows={2} defaultValue={x?.about ?? ""} />
      <TextField
        name="parameters"
        label={t("What differs each time")}
        hint={t("One on each line, such as version: The number of the release. Write it in a ticket in double braces, as {example}.", { example: "{{version}}" })}
        rows={2}
        defaultValue={written(x?.parameters ?? [])}
      />
      <PlanFields steps={steps} onChange={setSteps} />
    </Form>
  );
}

export function NewTemplate() {
  const { team = "" } = useParams();
  const go = useNavigate();
  const back = `/tickets/${team}/templates`;
  return (
    <Page
      title={t("New template")}
      crumbs={[
        { name: t("Tickets"), to: "/tickets" },
        { name: t("Templates"), to: back },
      ]}
    >
      <TemplateForm team={team} onDone={(x) => void go(`/tickets/template/${x.id}`)} onCancel={() => void go(back)} />
    </Page>
  );
}

export function OneTemplate() {
  const { id = "" } = useParams();
  const go = useNavigate();
  const read = useRead("templates.get", { template: id });
  const [editing, setEditing] = useState(false);
  const [made, setMade] = useState<Ops["templates.use"]["output"] | null>(null);
  return (
    <Loaded read={read}>
      {(x) => {
        const back = `/tickets/${x.team}/templates`;
        return (
          <ObjectPage
            subject={`template:${x.id}`}
            title={x.name}
            crumbs={[
              { name: t("Tickets"), to: "/tickets" },
              { name: t("Templates"), to: back },
            ]}
            actions={
              !editing && (
                <>
                  {x.parameters.length ? (
                    <FormButton
                      op="templates.use"
                      primary
                      icon={<CopyPlus aria-hidden="true" />}
                      submit={t("Create the tickets")}
                      input={(form) => ({
                        template: x.id,
                        values: Object.fromEntries(x.parameters.map((q) => [q.name, String(form.get(q.name) ?? "")])),
                      })}
                      onDone={setMade}
                    >
                      {x.parameters.map((q, i) => (
                        <TextField key={q.name} name={q.name} label={q.name} hint={q.about ?? ""} required autoFocus={i === 0} defaultValue={q.default ?? ""} />
                      ))}
                    </FormButton>
                  ) : (
                    <Act op="templates.use" input={{ template: x.id }} primary icon={CopyPlus} onDone={setMade} />
                  )}
                </>
              )
            }
            more={
              !editing && (
                <>
                  <button type="button" className="button" onClick={() => setEditing(true)}>
                    <Pencil aria-hidden="true" />
                    {t("Edit")}
                  </button>
                  <Act op="templates.remove" input={{ template: x.id }} onDone={() => void go(back)} />
                </>
              )
            }
            side={
              <Side title={t("Details")}>
                <Facts
                  facts={[
                    [t("Changed by"), <By key="who" of={x.changed_by} />],
                    [t("Changed"), <Time key="at" at={x.changed_at} />],
                  ]}
                />
              </Side>
            }
          >
            {editing ? (
              <TemplateForm team={x.team} template={x} onDone={() => setEditing(false)} onCancel={() => setEditing(false)} />
            ) : (
              <>
                {made && (
                  <Section title={t("Just created")}>
                    <TicketRows label={t("Just created")} tickets={made.tickets} />
                  </Section>
                )}
                {x.about && <Said text={x.about} />}
                {x.parameters.length > 0 && (
                  <Section title={t("What differs each time")}>
                    <dl className="fact-list">
                      {x.parameters.map((q) => (
                        <div key={q.name}>
                          <dt className="mono">{q.name}</dt>
                          <dd dir="auto">{q.about}</dd>
                        </div>
                      ))}
                    </dl>
                  </Section>
                )}
                <Section title={t("What it creates")}>
                  <PlanView steps={stepsOf(x.changes)} />
                </Section>
              </>
            )}
          </ObjectPage>
        );
      }}
    </Loaded>
  );
}
