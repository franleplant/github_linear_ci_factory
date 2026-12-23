// Actions of agents and programs that wait until a person approved exactly that (FAC-9): the rule that
// names them, what waits, and one request with all that would happen.
import { Suspense } from "react";
import { Link, useParams } from "react-router";
import { useAll, useRead } from "../../api/client";
import type { ApprovalOut, ApprovalPolicy, ApprovalState, Ops } from "../../api/ops.gen";
import { fromServer, plural, rich, t } from "../../text";
import { By, Facts, FormButton, Loaded, Page, Reference, Row, Rows, Said, Section, SelectField, StatusMark, TextField, Time, Who, useAreas } from "../../ui";
import { areaName, toolName } from "./tools";

type ApprovalPolicies = Ops["approvals.policies"]["output"];
const crumbs = [{ name: t("Agents"), to: "/agents/all" }, { name: t("Rules"), to: "/agents/rules" }];

function StateMark(p: { state: ApprovalState }) {
  switch (p.state) {
    case "waiting":
      return <StatusMark mark="half" tone="wait">{t("Waits for a person")}</StatusMark>;
    case "approved":
      return <StatusMark mark="done" tone="good">{t("Approved, not done yet")}</StatusMark>;
    case "used":
      return <StatusMark mark="done" tone="good">{t("Approved and done")}</StatusMark>;
    case "refused":
      return <StatusMark mark="failed" tone="bad">{t("Refused")}</StatusMark>;
    case "lapsed":
      return <StatusMark mark="empty">{t("Lapsed")}</StatusMark>;
  }
}

/** Where a rule holds, by name. */
function usePlaces(): Map<string, string> {
  const teams = useAll("access.teams", {}).data?.items ?? [];
  const repos = useAll("code.repositories", {}).data?.items ?? [];
  return new Map([["org", t("Everywhere")], ...teams.map((x): [string, string] => [x.scope, x.name]), ...repos.map((x): [string, string] => [`repo:${x.id}`, x.name])]);
}

/** Actions by area. Those that delete, merge or change access are open to see. */
function Actions(p: { all: ApprovalPolicies["operations"]; chosen: string[] }) {
  const by = new Map<string, ApprovalPolicies["operations"]>();
  for (const o of p.all) {
    const area = o.name.split(".")[0] ?? "";
    by.set(area, [...(by.get(area) ?? []), o]);
  }
  return (
    <fieldset className="approval-actions">
      <legend>{t("Actions that wait for a person")}</legend>
      {[...by].map(([area, all]) => {
        const some = all.filter((o) => p.chosen.includes(o.name) || p.chosen.includes(`${area}.*`)).length;
        return (
          <details key={area} open={some > 0}>
            <summary>
              {areaName(area)} {some > 0 && <span className="small muted">{plural(some, { one: "{n} chosen", other: "{n} chosen" })}</span>}
            </summary>
            {[...all].sort((a, b) => Number(b.destructive) - Number(a.destructive)).map((o) => (
              <label key={o.name} className="check-line">
                <input type="checkbox" name="operation" value={o.name} defaultChecked={p.chosen.includes(o.name) || p.chosen.includes(`${area}.*`)} />
                <span>{fromServer(o.title)}</span>
                {o.destructive && <span className="small muted">{t("cannot simply be undone")}</span>}
              </label>
            ))}
          </details>
        );
      })}
    </fieldset>
  );
}

function PolicyForm(p: { all: ApprovalPolicies; of?: ApprovalPolicy; places: Map<string, string> }) {
  const free = [...p.places].filter(([place]) => !p.all.policies.some((x) => x.place === place && x.operations.length > 0));
  return (
    <FormButton
      op="approvals.set_policy"
      label={p.of ? t("Change") : t("Name actions")}
      submit={t("Save")}
      editing={p.of && `rule:approval_policy:${p.of.place}`}
      input={(form) => ({ place: p.of?.place ?? String(form.get("place")), operations: form.getAll("operation").map(String), reason: String(form.get("reason")) })}
    >
      {!p.of && <SelectField name="place" label={t("Where")} options={free.map(([value, name]) => ({ value, name }))} />}
      <Actions all={p.all.operations} chosen={p.of?.operations ?? []} />
      <TextField name="reason" label={t("Why")} hint={t("Whoever has to wait reads it.")} rows={2} required />
    </FormButton>
  );
}

function RequestRow(p: { of: ApprovalOut }) {
  const x = p.of;
  return (
    <Row
      to={`/agents/approval/${x.id}`}
      title={fromServer(x.title)}
      meta={
        <>
          <Who id={x.by.member} /> · <Time at={x.at} />
        </>
      }
      status={<StateMark state={x.state} />}
    />
  );
}

export function Approvals() {
  const policies = useRead("approvals.policies", {});
  const list = useAll("approvals.list", {});
  const places = usePlaces();
  return (
    <Page title={t("Approvals")} crumbs={crumbs}>
      <Loaded read={list}>
        {(x) => (
          <Section title={t("Requests")}>
            {x.items.length === 0 ? (
              <p className="muted">{t("No agent has asked for an approval yet.")}</p>
            ) : (
              <Rows label={t("Requests")}>
                {x.items.map((a) => (
                  <RequestRow key={a.id} of={a} />
                ))}
              </Rows>
            )}
          </Section>
        )}
      </Loaded>
      <Loaded read={policies}>
        {(x) => {
          const set = x.policies.filter((one) => one.operations.length > 0);
          return (
            <Section title={t("Actions that wait for a person")} actions={<PolicyForm all={x} places={places} />}>
              <p className="muted">{t("They hold for agents, runs and programs. What a person does on screen needs no approval.")}</p>
              {set.map((one) => (
                <section key={one.place} className="approval-policy" aria-label={places.get(one.place) ?? one.place}>
                  <h3>
                    <Link to={`/agents/rule/${encodeURIComponent(`approval_policy:${one.place}`)}`}>{places.get(one.place) ?? one.place}</Link>
                  </h3>
                  <p>{one.operations.map(toolName).join(", ")}</p>
                  <PolicyForm key={one.version} all={x} of={one} places={places} />
                </section>
              ))}
            </Section>
          );
        }}
      </Loaded>
    </Page>
  );
}

/** A value of the input, as it was given. */
const shown = (v: unknown): string => (typeof v === "string" ? v : JSON.stringify(v, null, 2));

export function OneApproval() {
  const id = useParams().id ?? "";
  const read = useRead("approvals.get", { approval: id });
  const Discussion = useAreas().find((a) => a.discusses?.includes("approval"))?.discussion;
  return (
    <Loaded read={read}>
      {(x) => (
        <Page title={fromServer(x.title)} crumbs={[...crumbs, { name: t("Approvals"), to: "/agents/approvals" }]}>
          <p>
            <StateMark state={x.state} /> {x.answer && <><Who id={x.answer.by} /> <Time at={x.answer.at} /></>}
          </p>
          {x.answer?.comment && <Said text={x.answer.comment} />}
          <Facts
            facts={[
              [t("Asked by"), <span key="by"><By of={x.by} /> <Time at={x.at} /></span>],
              ...(x.by.run ? [[t("Run"), <Reference key="run" subject={`run:${x.by.run}`} />] as [string, React.ReactNode]] : []),
              ...x.behind.map((b): [string, React.ReactNode] => [
                t("Why it waits"),
                <span key={b.rule}>
                  {b.reason && <bdi>{b.reason}</bdi>} <Link to={`/agents/rule/${encodeURIComponent(b.rule)}`}>{t("Open the rule")}</Link>
                </span>,
              ]),
            ]}
          />
          {x.tells && <p>{t("Its run read something that not everyone who could read this may see. Approve it only if they may know what it says.")}</p>}
          {x.would.length + x.hidden > 0 && (
            <Section title={t("What it would do")}>
              <ul className="approval-would">
                {x.would.map((w, i) => (
                  <li key={`${w.event} ${w.to ?? i}`}>
                    {w.to ? rich("{thing}: {what}", { thing: <Reference subject={w.to} />, what: fromServer(x.happens[i] ?? w.event) }) : fromServer(x.happens[i] ?? w.event)}
                  </li>
                ))}
                {x.hidden > 0 && <li className="muted">{plural(x.hidden, { one: "{n} more, in a place that you cannot read", other: "{n} more, in places that you cannot read" })}</li>}
              </ul>
            </Section>
          )}
          <Section title={t("With exactly this")}>
            <dl className="approval-input">
              {Object.entries((x.input ?? {}) as Record<string, unknown>).map(([name, value]) => (
                <div key={name}>
                  <dt className="mono small">{name}</dt>
                  <dd dir="auto">{shown(value)}</dd>
                </div>
              ))}
            </dl>
          </Section>
          {Discussion && (
            <Section title={t("Decision")}>
              <Suspense>
                <Discussion subject={`approval:${x.id}`} />
              </Suspense>
            </Section>
          )}
        </Page>
      )}
    </Loaded>
  );
}
