// Which agents take which steps alone (FAC-9, FAC-34), for whoever answers for many of them: one line for each
// kind of step, and behind it one list to have many of them ask first. Also what a new agent begins with.
import { useMemo, useState } from "react";
import { Link } from "react-router";
import { useAll, useRead } from "../../api/client";
import type { Ops, StepOfAgents } from "../../api/ops.gen";
import { fromServer, inOrder, list, number, plural, t } from "../../text";
import { Form, FormButton, Loaded, Reference, Section, SelectField, StatusMark, TextField, Time, useMembers, usePlaces, Who } from "../../ui";
import { AreaPage } from "./AreaPage";
import { went, WentBadly } from "./Record";
import { toolName } from "./tools";

type OneAgent = Ops["approvals.of_agents"]["output"]["agents"][number];
type ForNew = Ops["approvals.for_new"]["output"];
/** What is offered where nobody has said anything yet: what others see at once, or cannot get back. */
const suggested = ["step:publish", "step:access", "step:delete"];

/** What something in a rule is called, a kind of step or a single action. */
const named = (steps: { name: string; title: string }[]) => (o: string) => {
  const step = steps.find((s) => s.name === o);
  return step ? fromServer(step.title) : toolName(o);
};

function NewOnes(p: { of: ForNew }) {
  const { operations, steps, can_change, behind } = p.of;
  const others = operations.filter((o) => !steps.some((s) => s.name === o));
  const isSet = operations.length > 0;
  const chosen = isSet ? operations : suggested;
  const why = behind[0];
  return (
    <Section
      title={t("New agents")}
      actions={
        can_change && (
          <FormButton
            op="approvals.set_for_new"
            label={isSet ? t("Change") : t("Have new ones ask first")}
            submit={t("Save")}
            editing={isSet ? "rule:asks_first_new:org" : undefined}
            input={(form) => ({ operations: [...form.getAll("step").map(String), ...others], reason: String(form.get("reason")) })}
          >
            <p>{t("Each agent that is added from now on begins with this. Those that are there do not change, and whoever answers for a new one can change it for that one.")}</p>
            <fieldset className="approval-actions">
              <legend>{t("What a new agent asks a person first")}</legend>
              {steps.map((s) => (
                <label key={s.name} className="check-line">
                  <input type="checkbox" name="step" value={s.name} defaultChecked={chosen.includes(s.name)} />
                  <span>{fromServer(s.title)}</span>
                </label>
              ))}
            </fieldset>
            <TextField name="reason" label={t("Why")} hint={t("It stands on the page of each agent that begins with this.")} rows={2} required defaultValue={isSet ? (why?.reason ?? "") : t("We get to know an agent before it does this alone.")} />
          </FormButton>
        )
      }
    >
      <p>{isSet ? t("They ask a person first: {steps}.", { steps: list(operations.map(named(steps))) }) : t("They ask nobody first.")}</p>
      {why && (
        <p className="small muted">
          <Who id={why.agreed_by} />: <bdi>{why.reason ?? t("No reason given")}</bdi>
        </p>
      )}
    </Section>
  );
}

/** One kind of step: who can take it, with a tick for each that asks first. */
function OneStep(p: { step: StepOfAgents; agents: OneAgent[]; sponsors: boolean }) {
  const { step } = p;
  const members = useMembers();
  const places = usePlaces();
  // What was ticked or unticked since the page was opened. The rest is as the server says.
  const [ticked, setTicked] = useState<Map<string, boolean>>(new Map());
  // The reason that the record gives, once someone goes by it.
  const [because, setBecause] = useState("");
  const did = useRead("activity.list", { kinds: step.events, limit: 200 }).data?.changes;
  const last = useMemo(() => {
    const found = new Map<string, { subject: string; at: number }>();
    for (const c of did ?? []) if (!found.has(c.by)) found.set(c.by, c);
    return found;
  }, [did]);
  const rows = p.agents
    .map((a) => ({ a, is: a.steps.find((s) => s.name === step.name), name: members.get(a.agent)?.name ?? "", last: last.get(a.agent) }))
    .flatMap((x) => (x.is ? [{ ...x, is: x.is }] : []))
    .toSorted((x, y) => inOrder(x.name, y.name));
  // A rule for everyone has it ask, whatever is ticked here.
  const free = rows.filter((x) => x.a.can_change && (x.is.own || x.is.stand !== "asks"));
  const asks = (x: (typeof rows)[number]) => ticked.get(x.a.agent) ?? x.is.own;
  const changed = free.filter((x) => asks(x) !== x.is.own);
  const all = free.length > 0 && free.every(asks);
  const tick = (which: typeof rows, on: boolean) => setTicked((now) => new Map([...now, ...which.map((x): [string, boolean] => [x.a.agent, on])]));
  const [ask, alone] = [changed.filter(asks).map((x) => x.a.agent), changed.filter((x) => !asks(x)).map((x) => x.a.agent)];
  const speaks = free.flatMap((x) => (x.is.record?.propose ? [{ ...x, record: x.is.record }] : []));
  const left = speaks.filter((x) => asks(x) !== (x.record.propose === "asks"));
  const goByIt = () => {
    setTicked((now) => new Map([...now, ...speaks.map((x): [string, boolean] => [x.a.agent, x.record.propose === "asks"])]));
    setBecause(speaks.map((x) => t("{agent}: {record}.", { agent: x.name, record: went(x.record) })).join(" "));
  };
  const reset = () => {
    setTicked(new Map());
    setBecause("");
  };
  return (
    <>
      {speaks.length > 0 && (
        <div className="alone-speaks" role="region" aria-label={t("What the record speaks for")}>
          {(["asks", "alone"] as const).map((what) => {
            const of = speaks.filter((x) => x.record.propose === what);
            return (
              of.length > 0 && (
                <div key={what}>
                  <p>{what === "asks" ? <StatusMark mark="warn" tone="bad">{t("The record speaks for asking first")}</StatusMark> : <StatusMark mark="done" tone="good">{t("The record speaks for letting these decide")}</StatusMark>}</p>
                  <ul className="small">
                    {of.map((x) => (
                      <li key={x.a.agent}>
                        <strong>
                          <bdi>{x.name}</bdi>
                        </strong>{" "}
                        {went(x.record)} <WentBadly over={x.record.over} />
                      </li>
                    ))}
                  </ul>
                </div>
              )
            );
          })}
          {left.length > 0 && (
            <button type="button" className="button" onClick={goByIt}>
              {t("Go by the record")}
            </button>
          )}
        </div>
      )}
      <p className="small muted">{t("Tick those that ask a person first. The others do this alone.")}</p>
      {free.length > 1 && (
        <label className="check-line alone-all">
          <input
            type="checkbox"
            checked={all}
            ref={(x) => {
              if (x) x.indeterminate = !all && free.some(asks);
            }}
            onChange={(e) => tick(free, e.target.checked)}
          />
          <strong>{t("All {n}", { n: number(free.length) })}</strong>
        </label>
      )}
      <ul className="alone-agents" aria-label={fromServer(step.title)}>
        {rows.map((x) => {
          const isFree = free.includes(x);
          const sponsor = members.get(x.a.agent)?.sponsor;
          return (
            <li key={x.a.agent}>
              <label className="check-line">
                <input type="checkbox" checked={isFree ? asks(x) : x.is.stand === "asks"} disabled={!isFree} onChange={(e) => tick([x], e.target.checked)} />
                <bdi>{x.name}</bdi>
              </label>
              <span className="alone-last finger small muted">
                {x.is.record ? (
                  went(x.is.record)
                ) : x.last && (
                  <>
                    {t("Last:")} <Reference subject={x.last.subject} plain /> <Time at={x.last.at} style="age" />
                  </>
                )}
              </span>
              <span className="alone-note small muted">
                {x.is.stand === "asks" && !x.is.own && t("A rule for everyone has it ask.")}
                {x.is.asks_in.length > 0 && !x.is.own && t("Asks first in {places} anyway", { places: list(x.is.asks_in.map((o) => places.find((y) => y.value === o)?.name ?? o)) })}
                {p.sponsors && sponsor && "member" in sponsor && <Who id={sponsor.member} />}
              </span>
            </li>
          );
        })}
      </ul>
      {changed.length > 0 && (
        <div className="alone-save" role="region" aria-label={t("Save")}>
          <p>
            <strong>
              {list([
                ...(ask.length > 0 ? [plural(ask.length, { one: "{n} more asks first", other: "{n} more ask first" })] : []),
                ...(alone.length > 0 ? [plural(alone.length, { one: "{n} decides alone from now on", other: "{n} decide alone from now on" })] : []),
              ])}
            </strong>
          </p>
          <Form
            op="approvals.set_for_agents"
            // It names only what changes, so it takes back nothing that someone else set meanwhile.
            editing={undefined}
            about={step.name}
            submit={t("Save")}
            input={(form) => ({ step: step.name, ask, alone, reason: String(form.get("reason")) })}
            onDone={reset}
            onCancel={reset}
            cancel={t("Leave as it was")}
          >
            <TextField key={because || (ask.length > 0 ? "ask" : "alone")} name="reason" label={t("Why")} required defaultValue={because || (ask.length > 0 ? t("I want to look at each of these first.") : t("I do not need to look at each of these any more."))} />
          </Form>
        </div>
      )}
    </>
  );
}

export function Alone() {
  const read = useRead("approvals.of_agents", {});
  const fresh = useRead("approvals.for_new", {});
  const me = useRead("access.me", {}).data?.id;
  const known = useAll("access.members", {});
  const members = useMembers();
  const [whose, setWhose] = useState("");
  const [words, setWords] = useState("");
  const [open, setOpen] = useState<string>();
  const wanted = words.toLowerCase().split(/\s+/).filter(Boolean);
  const isMine = (a: OneAgent) => {
    const s = members.get(a.agent)?.sponsor;
    return s != null && "member" in s && s.member === me;
  };
  return (
    <AreaPage at="/agents/alone">
      <Loaded read={known}>
        {() => (
          <Loaded read={read}>
            {(x) => {
              const mine = x.agents.filter(isMine);
              const split = mine.length > 0 && mine.length < x.agents.length;
              const which = split && whose !== "all" ? mine : x.agents;
              const agents = which.filter((a) => wanted.every((w) => (members.get(a.agent)?.name ?? "").toLowerCase().includes(w)));
              const counted = x.steps.map((step) => {
                const of = agents.flatMap((a) => a.steps.filter((s) => s.name === step.name));
                return { step, speaks: agents.filter((a) => a.can_change && a.steps.some((s) => s.name === step.name && s.record?.propose)).length, asks: of.filter((s) => s.own || s.stand === "asks").length, all: of.length };
              });
              const nobody = counted.filter((c) => c.all === 0);
              if (x.agents.length === 0) return <p className="muted">{t("There are no agents yet.")}</p>;
              return (
                <>
                  <form className="roster-find" onSubmit={(e) => e.preventDefault()}>
                    <TextField type="search" name="words" label={t("Find an agent")} placeholder={t("Name")} onChange={setWords} />
                    {split && (
                      <SelectField
                        name="whose"
                        label={t("Show")}
                        onChange={setWhose}
                        options={[
                          { value: "", name: t("Yours ({n})", { n: number(mine.length) }) },
                          { value: "all", name: t("All {n}", { n: number(x.agents.length) }) },
                        ]}
                      />
                    )}
                  </form>
                  {agents.length === 0 && <p className="muted" role="status">{t("No agent fits. Try fewer or other words.")}</p>}
                  <div className="alone-steps">
                    {counted
                      .filter((c) => c.all > 0)
                      .map(({ step, asks, all, speaks }) => (
                        <details key={step.name} open={open === step.name} onToggle={(e) => {
                            const is = e.currentTarget.open;
                            setOpen((now) => (is ? step.name : now === step.name ? undefined : now));
                          }}>
                          <summary>
                            <strong>{fromServer(step.title)}</strong>
                            <span className="alone-count">{all > asks ? plural(all - asks, { one: "{n} alone", other: "{n} alone" }) : t("none alone")}</span>
                            <span className="alone-count muted">{asks > 0 && plural(asks, { one: "{n} asks first", other: "{n} ask first" })}</span>
                            <span className="alone-decide">{speaks > 0 && <StatusMark mark="paused" tone="wait">{plural(speaks, { one: "{n} to decide", other: "{n} to decide" })}</StatusMark>}</span>
                          </summary>
                          {open === step.name && <OneStep step={step} agents={agents} sponsors={which !== mine} />}
                        </details>
                      ))}
                  </div>
                  {agents.length > 0 && nobody.length > 0 && <p className="small muted">{t("None of them has the access for these: {steps}.", { steps: list(nobody.map((c) => fromServer(c.step.title))) })}</p>}
                </>
              );
            }}
          </Loaded>
        )}
      </Loaded>
      <Loaded read={fresh}>{(x) => <NewOnes of={x} />}</Loaded>
      <p className="small muted">
        {t("A rule for every agent of a team, a repository or the organization is set under Approvals.")} <Link to="/agents/approvals">{t("Open approvals")}</Link>
      </p>
    </AreaPage>
  );
}

/** Beside the form for a new agent: what it begins with, if anything is set. */
export function BeginsWith() {
  const x = useRead("approvals.for_new", {}).data;
  if (!x || x.operations.length === 0) return null;
  return (
    <p className="small muted">
      {t("It asks a person first: {steps}. You can change that on its page.", { steps: list(x.operations.map(named(x.steps))) })}
    </p>
  );
}
