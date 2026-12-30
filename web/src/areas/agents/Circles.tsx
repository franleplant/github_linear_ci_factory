// Agents that get nowhere in one task: told what to do or ended in the inbox for all of them, and
// here one by one, with why (FAC-37).
import { Link } from "react-router";
import { useRead } from "../../api/client";
import type { CirclingTask, NeedAction, Ops } from "../../api/ops.gen";
import { fromServer, list, rich, t } from "../../text";
import { Act, FormButton, Loaded, Section, TextField, Time } from "../../ui";
import { AreaPage } from "./AreaPage";
import { Task, spent, usedOf } from "./Limits";

function TellThem(p: { runs: string[]; /** Whom, where several stand below each other. */ name?: string }) {
  const many = p.runs.length > 1;
  return (
    <FormButton op="agents.tell_these" primary={!p.name} label={p.name ? t("Tell {name} what to do", { name: p.name }) : many ? t("Tell them what to do") : t("Tell it what to do")} short={many ? t("Tell them what to do") : t("Tell it what to do")} submit={t("Send")} input={(form) => ({ runs: p.runs, text: String(form.get("text")) })}>
      <TextField name="text" label={many ? t("What they should do now") : t("What it should do now")} hint={many ? t("Each reads it before its next step.") : t("It reads this before its next step.")} rows={3} required autoFocus />
    </FormButton>
  );
}

/** In the inbox, for all that whoever reads it answers for. */
export function CirclesNeed(p: { actions: NeedAction[] }) {
  const end = p.actions.find((a) => a.op === "agents.end_tasks");
  if (!end) return null;
  const input = end.input as Ops["agents.end_tasks"]["input"];
  return (
    <div className="actions">
      <TellThem runs={input.runs} />
      <Act op="agents.end_tasks" input={input} label={fromServer(end.label ?? t("End it"))} done={t("Ended.")} />
      <Link className="button quiet" to={input.runs.length > 1 ? "/agents/circles" : `/agents/run/${input.runs[0]}`}>
        {input.runs.length > 1 ? t("Decide about each") : t("See what it did")}
      </Link>
    </div>
  );
}

function One(p: { of: CirclingTask }) {
  const x = p.of;
  return (
    <Task
      of={x}
      cost={x.nearest ? usedOf(x.nearest) : t("{cost} of {limit} spent", { cost: spent(x.cost), limit: spent(x.limit) })}
      also={
        <>
          {/* Where none is done yet, the line above says it all. */}
          {x.no_further && x.nearest && (x.done > 0 || x.parts === 0) && <span className="small muted">{x.done > 0 ? rich("The last part was done {when}", { when: <Time key="when" at={x.no_further.since} /> }) : rich("No part of a plan done since {when}", { when: <Time key="when" at={x.no_further.since} /> })}</span>}
          {x.no_further && !x.nearest && x.done > 0 && <span className="small muted">{rich("The last part was done {when}, and {cost} went since", { when: <Time key="when" at={x.no_further.since} />, cost: spent(x.no_further.cost) })}</span>}
          {x.no_further && !x.nearest && x.parts === 0 && <span className="small muted">{t("No part of a plan done for {cost}", { cost: spent(x.no_further.cost) })}</span>}
          {x.what.length > 0 && <span className="small muted">{t("Again and again: {what}", { what: list(x.what) })}</span>}
        </>
      }
      actions={
        <>
          <TellThem runs={[x.run]} name={x.agent_name} />
          <Act op="agents.end_tasks" input={{ runs: [x.run] }} of={x.agent_name} label={t("End it")} done={t("Ended.")} />
        </>
      }
    />
  );
}

export function CirclesList() {
  const read = useRead("agents.circling", {});
  return (
    <AreaPage at="/agents/circles">
      <Loaded read={read}>
        {({ items }) => (
          <Section title={t("Getting nowhere")} about={t("Agents that repeat the same steps, or used half of the money, requests or time of a task without a part of their plan getting done. Each was told before.")}>
            {items.length > 0 ? (
              <ul className="rows">
                {items.map((x) => (
                  <One key={x.run} of={x} />
                ))}
              </ul>
            ) : (
              <p className="muted">{t("Every agent that you answer for gets somewhere.")}</p>
            )}
          </Section>
        )}
      </Loaded>
    </AreaPage>
  );
}
