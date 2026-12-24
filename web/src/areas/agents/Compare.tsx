// Two versions of an agent or a workflow on the same past tasks: what each did, and whether one is better (FAC-23).
import { useState } from "react";
import { Link, useNavigate, useParams } from "react-router";
import { useAll, useRead } from "../../api/client";
import type { AgentOutcomeKind, Attempted, Better, ComparedTask, ComparisonMeasure, Ops } from "../../api/ops.gen";
import { duration, number, plural, t } from "../../text";
import { type Mark, type Tone, Act, By, FormButton, Loaded, Notice, Page, Reference, Said, Section, SelectField, StatusMark, Time } from "../../ui";
import { Changed, counts, HowMany, Improve, useOf } from "./Improve";
import { dollars } from "./parts";
import { Quality } from "./Quality";

type ComparisonOut = Ops["agents.comparison"]["output"];

const outcomes: Record<AgentOutcomeKind, [string, Mark, Tone | undefined]> = {
  done: [t("Done"), "done", "good"],
  partly: [t("Partly done"), "half", "wait"],
  failed: [t("Not done"), "failed", "bad"],
};
export function Comparisons(p: ({ agent: string } | { workflow: string }) & { versions: number[] }) {
  const go = useNavigate();
  const flow = "workflow" in p;
  const agent = useRead("agents.comparisons", { agent: flow ? "" : p.agent }, !flow);
  const workflow = useRead("agents.workflow_comparisons", { workflow: flow ? p.workflow : "" }, flow);
  const read = flow ? workflow : agent;
  const [latest, before] = p.versions;
  if (latest === undefined || before === undefined) return null;
  const options = p.versions.map((n) => ({ value: String(n), name: t("Version {n}", { n }) }));
  const fields = (
    <>
      <SelectField name="first" label={t("This version")} defaultValue={String(before)} options={options} />
      <SelectField name="second" label={t("With this one")} defaultValue={String(latest)} options={options} />
      <HowMany />
    </>
  );
  const chosen = (form: FormData) => ({ first: Number(form.get("first")), second: Number(form.get("second")), ...counts(form) });
  const done = (c: { id: string }) => void go(`/agents/compare/${c.id}`);
  return (
    <Section
      title={t("Versions on the same tasks")}
      folded
      actions={
        "workflow" in p ? (
          <FormButton op="agents.compare_workflow" label={t("Compare versions")} submit={t("Compare")} input={(form) => ({ workflow: p.workflow, ...chosen(form) })} onDone={done}>
            {fields}
          </FormButton>
        ) : (
          <FormButton op="agents.compare" label={t("Compare versions")} submit={t("Compare")} input={(form) => ({ agent: p.agent, ...chosen(form) })} onDone={done}>
            {fields}
          </FormButton>
        )
      }
    >
      <Loaded read={read} empty={(x) => x.items.length === 0 && <p className="muted">{t("Have two versions do the same past tasks again, to see whether a change made it better. They only rehearse, so nothing they do is kept.")}</p>}>
        {(x) => (
          <ul className="plain">
            {x.items.map((c) => (
              <li key={c.id}>
                <Link to={`/agents/compare/${c.id}`}>{t("Version {a} and version {b}", { a: c.first, b: c.second })}</Link>{" "}
                <span className="small muted">
                  {plural(c.tasks, { one: "{n} task", other: "{n} tasks" })} <By of={c.by} /> <Time at={c.at} />
                </span>
              </li>
            ))}
          </ul>
        )}
      </Loaded>
    </Section>
  );
}

/** Which was better at one thing, in a sentence that says how many tasks it goes by. */
function verdict(x: ComparisonOut, m: ComparisonMeasure, better: (version: number) => string): string {
  const tasks = m.first + m.second + m.same;
  if (m.verdict === "too_few") return plural(tasks, { one: "Only {n} task counts, which is too few to say.", other: "Only {n} tasks count, which is too few to say." });
  if (m.first + m.second === 0) return t("No difference.");
  if (m.verdict === "not_clear") return t("No clear difference. Chance could explain this one.");
  return better(m.verdict === "first" ? x.first : x.second);
}

function Attempt(p: { version: number; one: Attempted; at: string }) {
  const o = p.one.outcome;
  const [name, mark, tone] = o ? outcomes[o.outcome] : [t("At work"), "half" as Mark, "active" as Tone];
  return (
    <div className="attempt">
      <p>
        <strong>{t("Version {n}", { n: p.version })}</strong>{" "}
        <StatusMark mark={mark} {...(tone && { tone })}>
          {name}
        </StatusMark>
      </p>
      {o && <Said text={o.summary} />}
      {o && (o.not_done?.length ?? 0) > 0 && (
        <ul>
          {o.not_done?.map((x) => (
            <li key={x} dir="auto">
              {x}
            </li>
          ))}
        </ul>
      )}
      <p className="small muted tabular">
        {dollars(p.one.cost)} · {duration(p.one.time)} · <Link to={`${p.at}/${p.one.run}`}>{t("What it did")}</Link>
      </p>
    </div>
  );
}

function Task(p: { x: ComparisonOut; task: ComparedTask; number: number }) {
  const { x, task } = p;
  const at = x.workflow ? "/workflows/run" : "/agents/run";
  const ended = task.first.outcome && task.second.outcome;
  const choices: [Better, string][] = [
    ["first", t("Version {n} did it better", { n: x.first })],
    ["same", t("No difference")],
    ["second", t("Version {n} did it better", { n: x.second })],
  ];
  const judged = task.judged && choices.find(([b]) => b === task.judged?.better)?.[1];
  return (
    <li>
      <h3>
        {number(p.number)}. <Link to={`${at}/${task.past}`} dir="auto">{x.workflow ? t("Run {n}", { n: p.number }) : task.task}</Link>{" "}
        {x.workflow && task.task && !task.task.startsWith("workflow:") && <Reference subject={task.task} />}
      </h3>
      <div className="agent-tries">
        <Attempt version={x.first} one={task.first} at={at} />
        <Attempt version={x.second} one={task.second} at={at} />
      </div>
      {judged && task.judged ? (
        <p className="judged">
          <By of={task.judged.by} /> <span>{judged}</span> <Act op="agents.judge" input={{ comparison: x.id, task: task.past }} label={t("Take back")} />
        </p>
      ) : (
        ended && (
          <div className="judged" role="group" aria-label={t("Which did task {n} better?", { n: p.number })}>
            {choices.map(([better, name]) => (
              <Act key={better} op="agents.judge" input={{ comparison: x.id, task: task.past, better }} label={name} />
            ))}
          </div>
        )
      )}
    </li>
  );
}

function Results(p: { x: ComparisonOut }) {
  const { x } = p;
  const [all, setAll] = useState(false);
  const measures: [string, ComparisonMeasure, (v: number) => string][] = [
    [t("How it went"), x.outcome, (n) => t("Version {n} did better.", { n })],
    [t("Cost"), x.cost, (n) => t("Version {n} costs less.", { n })],
    [t("Time"), x.time, (n) => t("Version {n} is quicker.", { n })],
  ];
  const versions = [x.first, x.second] as const;
  // Where they differ is what there is to look at.
  const differ = x.tasks.filter((c) => c.first.outcome?.outcome !== c.second.outcome?.outcome || c.judged);
  const shown = all ? x.tasks : differ.length > 0 ? differ : x.tasks.slice(0, 3);
  return (
    <>
      {x.open > 0 && (
        <Notice title={plural(x.open, { one: "{n} task is still being done", other: "{n} tasks are still being done" })}>{t("The numbers below go by what is finished, and change as the others end.")}</Notice>
      )}
      {x.proposed && (
        <Section title={t("The proposed change")}>
          <Said text={x.proposed.about} />
          <Changed agent={x.agent} workflow={x.workflow} version={x.first} text={x.proposed.text} />
          {x.proposed.applied ? (
            <StatusMark mark="done" tone="good">
              {t("In force as version {n}", { n: x.proposed.applied })}
            </StatusMark>
          ) : (
            x.can_apply && <Act op="agents.apply_improvement" input={{ comparison: x.id }} label={t("Put it in force")} primary />
          )}
        </Section>
      )}
      <Section title={t("Which is better")}>
        <div className="table-room" tabIndex={0} role="region" aria-label={t("Which is better")}>
          <table className="models">
            <thead>
              <tr>
                <td />
                {versions.map((n) => (
                  <th key={n} scope="col">
                    {t("Version {n} better", { n })}
                  </th>
                ))}
                <th scope="col">{t("The same")}</th>
                <th scope="col">{t("So")}</th>
              </tr>
            </thead>
            <tbody>
              {measures.map(([name, m, better]) => (
                <tr key={name} className="tabular">
                  <th scope="row">{name}</th>
                  <td>{number(m.first)}</td>
                  <td>{number(m.second)}</td>
                  <td>{number(m.same)}</td>
                  <td>{m.verdict === "first" || m.verdict === "second" ? <strong>{verdict(x, m, better)}</strong> : verdict(x, m, better)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        <p className="small muted">
          {plural(x.counted, { one: "{n} task counts, because both finished it.", other: "{n} tasks count, because both finished them." })}{" "}
          {t("How it went is what each agent said about its own work, until a person judges it below. Cost and time go by the tasks that both did at least in part. One is called better only if chance would give that less than once in 20 times.")}
        </p>
        {x.hidden > 0 && <p className="small muted">{plural(x.hidden, { one: "{n} task is left out, because you cannot read all that was read for it.", other: "{n} tasks are left out, because you cannot read all that was read for them." })}</p>}
      </Section>
      <Section title={t("In all")}>
        <div className="table-room" tabIndex={0} role="region" aria-label={t("In all")}>
          <table className="models">
            <thead>
              <tr>
                <td />
                {[t("Done"), t("Partly done"), t("Not done"), t("Cost"), t("Time")].map((h) => (
                  <th key={h} scope="col">
                    {h}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {versions.map((n, i) => {
                const all = x.totals[i];
                return (
                  all && (
                    <tr key={n} className="tabular">
                      <th scope="row">{t("Version {n}", { n })}</th>
                      <td>{number(all.done)}</td>
                      <td>{number(all.partly)}</td>
                      <td>{number(all.failed)}</td>
                      <td>{dollars(all.cost)}</td>
                      <td>{duration(all.time)}</td>
                    </tr>
                  )
                );
              })}
            </tbody>
          </table>
        </div>
      </Section>
      <Section title={differ.length > 0 && !all ? t("Tasks that went differently") : t("Tasks")}>
        <ol className="agent-compared">
          {shown.map((c) => (
            <Task key={c.past} x={x} task={c} number={x.tasks.indexOf(c) + 1} />
          ))}
        </ol>
        {shown.length < x.tasks.length && (
          <button type="button" className="button" onClick={() => setAll(true)}>
            {plural(x.tasks.length, { one: "Show {n} task", other: "Show all {n} tasks" })}
          </button>
        )}
      </Section>
      <p className="small muted">{x.workflow ? t("Nothing they did was kept or sent. Agents rehearsed on what is there now, which may differ from then. Commands ran without secrets, those that need one did not run, and every other step only said what it would do.") : t("Both only rehearsed: they read what is there now, which may differ from when the task was new, and nothing they did was kept or sent. Helpers and changes from programs on their machine are not part of a rehearsal.")}</p>
    </>
  );
}

export function OneComparison() {
  const { id = "" } = useParams();
  const read = useRead("agents.comparison", { comparison: id });
  const crumbs = useOf(read.data);
  return (
    <Loaded read={read}>
      {(x) => (
        <Page title={t("Version {a} and version {b}", { a: x.first, b: x.second })} crumbs={crumbs}>
          <Results x={x} />
        </Page>
      )}
    </Loaded>
  );
}

/** What came of a workflow's work, and how to make it better (FAC-22 to FAC-24). */
export function WorkflowResults() {
  const { id = "" } = useParams();
  const read = useRead("workflows.get", { workflow: id });
  const versions = useAll("workflows.versions", { workflow: id }).data?.items.map((v) => v.number) ?? [];
  return (
    <Loaded read={read}>
      {({ workflow: w }) => (
        <Page
          title={t("What came of {name}", { name: w.name })}
          crumbs={[
            { name: t("Workflows"), to: "/workflows/all" },
            { name: w.name, to: `/workflows/w/${w.id}` },
          ]}
        >
          <Quality workflow={w.id} />
          <Improve workflow={w.id} />
          <Comparisons workflow={w.id} versions={versions.sort((a, b) => b - a)} />
        </Page>
      )}
    </Loaded>
  );
}
