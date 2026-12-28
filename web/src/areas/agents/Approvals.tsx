// Actions of agents and programs that wait until a person approved exactly that (FAC-9): the rule that
// names them, what waits, and one request with all that would happen.
import { Suspense, useState } from "react";
import { Link, useParams } from "react-router";
import { titleOf, useAll, useRead } from "../../api/client";
import { type ApprovalOut, type ApprovalPolicy, type ApprovalState, type OpName, type Ops, ops } from "../../api/ops.gen";
import { fromServer, list, plural, t } from "../../text";
import { Act, By, Facts, FormButton, Loaded, Page, Reference, Row, Rows, Said, Section, SelectField, StatusMark, TextField, Time, Who, useAreas } from "../../ui";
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

/** In the order in which each group is first seen. */
function grouped<T>(all: T[], by: (one: T) => string): Map<string, T[]> {
  const groups = new Map<string, T[]>();
  for (const one of all) groups.set(by(one), [...(groups.get(by(one)) ?? []), one]);
  return groups;
}

/** Such as `Tickets: Cancel ticket, Edit ticket`, with each area named once. */
function byArea(operations: string[], steps: ApprovalPolicies["steps"]): string {
  const named = steps.filter((s) => operations.includes(s.name)).map((s) => fromServer(s.title));
  const areas = grouped(operations.filter((o) => !o.startsWith("step:")), (o) => o.split(".")[0] ?? "");
  const others = [...areas].map(([area, all]) => {
      const every = all.find((o) => o.endsWith(".*"));
      return every ? toolName(every) : t("{area}: {actions}", { area: areaName(area), actions: list(all.map((o) => (o in ops ? titleOf(o as OpName) : o))) });
  });
  return [...(named.length > 0 ? [list(named)] : []), ...others].join("; ");
}

/** Where a rule holds, by name. */
function usePlaces(): Map<string, string> {
  const teams = useAll("access.teams", {}).data?.items ?? [];
  const repos = useAll("code.repositories", {}).data?.items ?? [];
  return new Map([["org", t("Everywhere")], ...teams.map((x): [string, string] => [x.scope, x.name]), ...repos.map((x): [string, string] => [`repo:${x.id}`, x.name])]);
}

/** Actions by area, those that cannot be undone first. What is not looked for is hidden, and stays chosen. */
function Actions(p: { all: ApprovalPolicies["operations"]; chosen: string[] }) {
  const [text, setText] = useState("");
  const words = text.toLowerCase().split(/\s+/).filter(Boolean);
  const isChosen = (o: { name: string }) => p.chosen.includes(o.name) || p.chosen.includes(`${o.name.split(".")[0]}.*`);
  const areas = [...grouped(p.all, (o) => o.name.split(".")[0] ?? "")].map(([area, all]) => {
    const fits = (o: { title: string }) => words.every((w) => `${areaName(area)} ${fromServer(o.title)}`.toLowerCase().includes(w));
    return { area, all: [...all].sort((a, b) => Number(b.destructive) - Number(a.destructive)), fits, some: all.filter(isChosen).length };
  });
  return (
    <fieldset className="approval-actions" aria-label={t("Single actions")}>
      <TextField name="find" type="search" label={t("Find an action")} placeholder={t("Such as merge, delete or tickets")} onChange={setText} />
      <div>
        {areas.map(({ area, all, fits, some }) => (
          <details key={`${area} ${words.length > 0}`} open={some > 0 || words.length > 0} hidden={!all.some(fits)}>
            <summary>
              {areaName(area)} {some > 0 && <span className="small muted">{plural(some, { one: "{n} chosen", other: "{n} chosen" })}</span>}
            </summary>
            {all.map((o) => (
              <label key={o.name} className="check-line" hidden={!fits(o)}>
                <input type="checkbox" name="operation" value={o.name} defaultChecked={isChosen(o)} />
                <span>{fromServer(o.title)}</span>
                {o.destructive && <span className="small muted">{t("cannot simply be undone")}</span>}
              </label>
            ))}
          </details>
        ))}
        {!areas.some((a) => a.all.some(a.fits)) && <p className="muted">{t("No action has these words.")}</p>}
      </div>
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
      <fieldset className="approval-actions">
        <legend>{t("Steps that wait for a person")}</legend>
        {p.all.steps.map((s) => (
          <label key={s.name} className="check-line">
            <input type="checkbox" name="operation" value={s.name} defaultChecked={p.of?.operations.includes(s.name) ?? false} />
            <span>{fromServer(s.title)}</span>
          </label>
        ))}
      </fieldset>
      <details className="approval-single" open={p.of?.operations.some((o) => !o.startsWith("step:")) ?? false}>
        <summary>{t("Single actions")}</summary>
        <Actions all={p.all.operations} chosen={p.of?.operations ?? []} />
      </details>
      <TextField name="reason" label={t("Why")} hint={t("Whoever has to wait reads it.")} rows={2} required />
    </FormButton>
  );
}

/** The first thing it would touch, which tells one request from the next. */
const aboutOf = (x: ApprovalOut): string | undefined => x.would.find((w) => w.to)?.to ?? undefined;

function Requests(p: { title: string; items: ApprovalOut[] }) {
  if (p.items.length === 0) return null;
  return (
    <Section title={p.title}>
      <Rows label={p.title} className="approval-rows">
        {p.items.map((x) => {
          const about = aboutOf(x);
          return (
            <li key={x.id} className="row">
              <Link className="row-main" to={`/agents/approval/${x.id}`}>
                <span className="name">{fromServer(x.title)}</span>
              </Link>
              <span className="approval-about">{about && <Reference subject={about} plain />}</span>
              <span className="approval-by">
                <Who id={x.by.member} />
              </span>
              <span className="approval-state">{x.state !== "waiting" && <StateMark state={x.state} />}</span>
              <span className="approval-age muted">
                <Time at={x.at} style="age" />
              </span>
            </li>
          );
        })}
      </Rows>
    </Section>
  );
}

/** Agents that ask first by a rule of their own, which is set on their page. */
function OneByOne() {
  const own = useRead("rules.list", {}).data?.rules.filter((r) => r.id.startsWith("asks_first:")) ?? [];
  return (
    <Section title={t("For one agent only")} actions={<Link to="/agents/alone">{t("What agents do alone")}</Link>}>
      <p className="muted">{t("What a single agent asks first is set on its page, or for many at once under What agents do alone.")}</p>
      {own.length > 0 && (
        <Rows label={t("For one agent only")}>
          {own.map((r) => (
            <Row key={r.id} to={r.reads.address} title={fromServer(r.reads.title)} meta={plural(r.reads.says.length, { one: "{n} step", other: "{n} steps" })} />
          ))}
        </Rows>
      )}
    </Section>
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
          <>
            {!x.items.some((a) => a.state === "waiting") && <p className="muted">{t("No action waits for an approval now.")}</p>}
            <Requests title={t("Waiting for a person")} items={x.items.filter((a) => a.state === "waiting")} />
            <Requests title={t("Answered")} items={x.items.filter((a) => a.state !== "waiting")} />
          </>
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
                  <div className="approval-what">
                    <div>
                      <h3>
                        <Link to={`/agents/rule/${encodeURIComponent(`approval_policy:${one.place}`)}`}><bdi>{places.get(one.place) ?? one.place}</bdi></Link>
                      </h3>
                      <p className="muted">{byArea(one.operations, x.steps)}</p>
                    </div>
                    <PolicyForm key={one.version} all={x} of={one} places={places} />
                  </div>
                </section>
              ))}
            </Section>
          );
        }}
      </Loaded>
      <OneByOne />
    </Page>
  );
}

/** A value of the input, as it was given. */
const shown = (v: unknown): string => (typeof v === "string" ? v : JSON.stringify(v, null, 2));
/** What a field names, where it names an object by its id. */
const NAMES: Record<string, string> = { ticket: "ticket", pull: "pull", project: "project", initiative: "initiative", cycle: "cycle", document: "document", agent: "agent", workflow: "workflow", run: "run", repo: "repo" };
/** Fields whose name alone says too little. */
const FIELDS: Record<string, string> = { repo: t("Repository"), at: t("From") };

/** Exactly what the action is given. Where it edits a ticket, what stands there now is beside it. */
function Given(p: { of: ApprovalOut }) {
  const x = p.of;
  const input = Object.entries((x.input ?? {}) as Record<string, unknown>);
  const id = input.find(([name]) => name === "ticket")?.[1];
  const edits = x.operation === "tickets.update" && typeof id === "string" && (x.state === "waiting" || x.state === "approved");
  const now = useRead("tickets.get", { ticket: String(id) }, edits).data?.ticket as Record<string, unknown> | undefined;
  return (
    <dl className="approval-input">
      {input.map(([name, value]) => {
        const kind = NAMES[name];
        const before = now?.[name];
        return (
          <div key={name}>
            <dt>{FIELDS[name] ?? fromServer(name.charAt(0).toUpperCase() + name.slice(1).replaceAll("_", " "))}</dt>
            <dd dir="auto">
              {kind && (typeof value === "string" || typeof value === "number") ? <Reference subject={`${kind}:${value}`} /> : shown(value)}
              {before != null && before !== "" && name !== "ticket" && shown(before) !== shown(value) && (
                <p className="muted small">
                  {t("Now:")} <span dir="auto">{shown(before)}</span>
                </p>
              )}
            </dd>
          </div>
        );
      })}
    </dl>
  );
}

/** Who asks, why it had to wait, and what it tells others. */
function Behind(p: { of: ApprovalOut }) {
  const x = p.of;
  return (
    <>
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
    </>
  );
}

/** What someone reads before they approve it, wherever they are asked. */
export function ApprovalInShort(p: { id: string }) {
  const x = useRead("approvals.get", { approval: p.id }).data;
  if (!x) return null;
  return (
    <div className="approval-short">
      <Given of={x} />
      <Behind of={x} />
    </div>
  );
}

/** The two answers, for whoever can give them. The question itself is below, with what people said about it. */
function Answers(p: { decision: string }) {
  const d = useRead("decisions.get", { decision: p.decision }).data;
  if (!d?.can_answer || d.decision.state !== "open") return null;
  return (
    <>
      <FormButton op="decisions.answer" label={t("Refuse")} submit={t("Refuse")} input={(form) => ({ decision: p.decision, option: 1, comment: String(form.get("comment")) })}>
        <TextField name="comment" label={t("Why not?")} hint={t("Whoever asked reads it.")} rows={2} autoFocus />
      </FormButton>
      <Act op="decisions.answer" input={{ decision: p.decision, option: 0 }} label={t("Approve")} primary />
    </>
  );
}

export function OneApproval() {
  const id = useParams().id ?? "";
  const read = useRead("approvals.get", { approval: id });
  const Discussion = useAreas().find((a) => a.discusses?.includes("approval"))?.discussion;
  return (
    <Loaded read={read}>
      {(x) => {
        // Several things can happen to one object. It is named once.
        const things = [...grouped(x.would.map((w, i) => ({ to: w.to ?? "", what: fromServer(x.happens[i] ?? w.event) })), (w) => w.to)];
        return (
          <Page title={fromServer(x.title)} crumbs={[...crumbs, { name: t("Approvals"), to: "/agents/approvals" }]} actions={x.state === "waiting" && x.decision && <Answers decision={x.decision} />}>
            <p>
              <StateMark state={x.state} /> {x.answer && <><Who id={x.answer.by} /> <Time at={x.answer.at} /></>}
            </p>
            {x.answer?.comment && <Said text={x.answer.comment} />}
            <Behind of={x} />
            <Section title={t("With exactly this")}>
              <Given of={x} />
            </Section>
            {x.would.length + x.hidden > 0 && (
              <Section title={t("What it would do")}>
                <ul className="approval-would">
                  {things.map(([to, all]) => (
                    <li key={to}>
                      {to && <Reference subject={to} />}
                      <span className="muted small">{all.map((w) => w.what).join(" ")}</span>
                    </li>
                  ))}
                  {x.hidden > 0 && <li className="muted">{plural(x.hidden, { one: "{n} more, in a place that you cannot read", other: "{n} more, in places that you cannot read" })}</li>}
                </ul>
              </Section>
            )}
            {Discussion && (
              <Section title={t("Decision")}>
                <Suspense>
                  <Discussion subject={`approval:${x.id}`} />
                </Suspense>
              </Section>
            )}
          </Page>
        );
      }}
    </Loaded>
  );
}
