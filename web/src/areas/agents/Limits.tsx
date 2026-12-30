// Tasks of agents that used up what they may, which is money, requests to a model or time: given more or ended in the inbox for all of them, and here one by
// one, with what came of it so far (FAC-16).
import type { ReactNode } from "react";
import { Link } from "react-router";
import { useRead } from "../../api/client";
import type { AgentUsedOf, CirclingTask, NeedAction, Ops, TaskAtLimit } from "../../api/ops.gen";
import { fromServer, plural, rich, t } from "../../text";
import { Act, FormButton, Loaded, Reference, Section, TextField, Time, Who } from "../../ui";
import { AreaPage } from "./AreaPage";
import { dollars } from "./parts";

/** In the inbox, for all that wait for the same person. */
export function LimitNeed(p: { actions: NeedAction[]; children: ReactNode }) {
  const of = (op: string) => p.actions.find((a) => a.op === op);
  const give = of("agents.give_more");
  const end = of("agents.end_tasks");
  const runs = (give?.input as Ops["agents.give_more"]["input"] | undefined)?.runs ?? [];
  return (
    <div className="actions">
      {give && <Act op="agents.give_more" input={give.input as Ops["agents.give_more"]["input"]} label={fromServer(give.label ?? t("Give more"))} primary done={t("Given. The work goes on.")} />}
      {end && <Act op="agents.end_tasks" input={end.input as Ops["agents.end_tasks"]["input"]} label={fromServer(end.label ?? t("End it"))} done={t("Ended.")} />}
      {runs.length === 1 ? <Another run={runs[0]!}>{p.children}</Another> : p.children}
    </div>
  );
}
/** Another amount can be given only of money. */
function Another(p: { run: string; children: ReactNode }) {
  const read = useRead("agents.at_limit", { run: p.run });
  const x = read.data?.items[0];
  if (!x) return null;
  return x.reached ? <Link className="button quiet" to={`/agents/run/${p.run}`}>{t("See what it did")}</Link> : p.children;
}

/** Cents say enough, if there are any. */
export const spent = (n: number) => dollars(n < 1e4 ? n : Math.round(n / 1e4) * 1e4);

/** How much of a limit went, where that is not money. */
export const usedOf = (x: AgentUsedOf): string => {
  if (x.of === "requests") return t("{used} of {limit} requests used", { used: x.used, limit: x.limit });
  if (x.of === "time") return t("{used} of {limit} minutes used", { used: x.used, limit: x.limit });
  return t("{cost} of {limit} spent", { cost: spent(x.used), limit: spent(x.limit) });
};

function More(p: { of: TaskAtLimit }) {
  const x = p.of;
  // Of these it gets as much as it had in the beginning, so there is nothing to ask.
  if (x.reached) {
    const more = x.reached.of === "time" ? plural(x.more, { one: "Give {n} more minute", other: "Give {n} more minutes" }) : plural(x.more, { one: "Give {n} more request", other: "Give {n} more requests" });
    return <Act op="agents.give_more" input={{ runs: [x.run] }} of={x.agent_name} label={more} done={t("Given. The work goes on.")} />;
  }
  return (
      <FormButton op="agents.give_more" label={t("Give {name} more", { name: x.agent_name })} short={t("Give more")} submit={t("Give more")} input={(form) => ({ runs: [x.run], dollars: Number(form.get("dollars")) })}>
        <p>{t("“{task}” cost {cost} so far. It goes on where it stopped.", { task: x.name, cost: spent(x.cost) })}</p>
        <TextField name="dollars" type="number" label={t("How much more, in dollars")} hint={t("Only this task gets it.")} defaultValue={String(x.more / 1e6)} required autoFocus />
      </FormButton>
  );
}

/** A task of an agent that whoever answers for it decides about, with how far it is. */
export function Task(p: { of: TaskAtLimit | CirclingTask; cost: string; also?: ReactNode; actions: ReactNode }) {
  const x = p.of;
  return (
    <li className="row asked-row">
      <span className="asked-what">
        {x.about?.startsWith("ticket:") ? <Reference subject={x.about} plain whenNear /> : <Link to={`/workflows/run/${x.run}`} dir="auto">{x.name}</Link>}
        <span className="asked-who small muted">
          <Who id={x.agent} />
          <span>{p.cost}</span>
          {x.parts > 0 && <span>{t("{done} of {parts} parts done", { done: x.done, parts: x.parts })}</span>}
          <Time at={x.since} />
          <Link to={`/agents/run/${x.run}`} aria-label={t("What {name} did", { name: x.agent_name })}>{t("What it did")}</Link>
        </span>
        {x.because && <span className="small muted">{fromServer(x.because)}</span>}
        {p.also}
        {x.said && <q dir="auto">{x.said}</q>}
        {x.said && x.untrusted && <span className="small muted">{t("It read something from outside before it said this.")}</span>}
      </span>
      <span className="actions">{p.actions}</span>
    </li>
  );
}
function One(p: { of: TaskAtLimit }) {
  const x = p.of;
  return (
    <Task
      of={x}
      cost={x.reached ? usedOf(x.reached) : t("{cost} spent", { cost: spent(x.cost) })}
      also={
        <>
          {x.rest_elsewhere && <span className="small muted">{t("The rest of what it may cost went to its machine or to other steps.")}</span>}
          {x.repeats != null && <span className="small muted">{t("It went in circles.")}</span>}
          {x.kept_until != null && <span className="small muted">{rich("Its machine is kept until {when}", { when: <Time at={x.kept_until} /> })}</span>}
          {x.begins_again && <span className="small muted">{t("Its machine is gone, so it begins again with what it had pushed.")}</span>}
        </>
      }
      actions={
        <>
          <More of={x} />
          <Act op="agents.end_tasks" input={{ runs: [x.run] }} of={x.agent_name} label={t("End it")} done={t("Ended.")} />
        </>
      }
    />
  );
}

export function LimitList() {
  const read = useRead("agents.at_limit", {});
  return (
    <AreaPage at="/agents/limits">
      <Loaded read={read}>
        {({ items }) => (
          <Section title={t("Used up what they may")} about={t("Tasks that reached what one task of their agent may cost, how often it may ask its model, or how long it may take. They end after three days if nobody decides. The machine of an agent that works in a program of its own is kept for two hours, and costs as before.")}>
            {items.length > 0 ? (
              <ul className="rows">
                {items.map((x) => (
                  <One key={x.run} of={x} />
                ))}
              </ul>
            ) : (
              <p className="muted">{t("No task waits for more from you.")}</p>
            )}
          </Section>
        )}
      </Loaded>
    </AreaPage>
  );
}

/** On the page of the run, in place of resuming it, which would only stop it again. */
export function RunAtLimit(p: { /** Absent if something else holds it. */ run: string | undefined; children: ReactNode }) {
  const x = useRead("agents.at_limit", { run: p.run ?? "" }, p.run !== undefined).data?.items[0];
  return x ? <More of={x} /> : p.children;
}
