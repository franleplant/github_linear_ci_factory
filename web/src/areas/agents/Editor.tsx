// Describing an agent, as a form or as text. Both are always the same agent (FAC-1).
import { useEffect, useState } from "react";
import { useNavigate, useParams } from "react-router";
import { titleOf, useAll, useRead } from "../../api/client";
import type { AgentDefinition, AgentHand, AgentProblem, Effort, MachineSize, Ops } from "../../api/ops.gen";
import { fromServer, list, plural, t } from "../../text";
import { Form, HereAgain, Loaded, Notice, Page, useKept, Part } from "../../ui";
import { BeginsWith } from "./Alone";
import { Another } from "./Another";
import { Describe } from "./Describe";
import { Choose, Labelled, Line, Tick } from "./fields";
import { areaName, areas } from "./tools";

type Provider = Ops["providers.list"]["output"]["items"][number];

export const effortNames: Record<Effort, string> = {
  low: t("A little, for simple work"),
  medium: t("As usual"),
  high: t("Thoroughly"),
  xhigh: t("Very thoroughly"),
  max: t("As much as it can, which costs most"),
};
export const levelNames = { read: t("can read"), write: t("can change"), manage: t("can manage") };
type Level = keyof typeof levelNames;

/** Whole areas, or single operations in them. */
function Tools(p: { tools: string[]; onChange: (tools: string[]) => void }) {
  const has = (x: string) => p.tools.includes(x);
  const set = (x: string, on: boolean) => p.onChange(on ? [...p.tools, x] : p.tools.filter((y) => y !== x));
  const connected = (useRead("connections.list", {}).data?.items ?? []).map((c) => ({
    area: `@${c.id}`,
    name: c.name,
    whole: t("Everything that is allowed there, also what is added later"),
    all: c.tools.map((x) => ({ op: `@${c.id}.${x.name}`, title: x.about })),
  }));
  const own = areas.map(({ area, all }) => ({ area, name: areaName(area), whole: t("Everything here, also what is added later"), all: all.map((op) => ({ op: op as string, title: titleOf(op) })) }));
  return (
    <div className="agents-tools">
      {[...connected, ...own].map((g) => {
        const whole = `${g.area}.*`;
        const some = g.all.filter((x) => has(x.op)).length;
        return (
          <details key={g.area}>
            <summary>
              {g.area.startsWith("@") ? <bdi>{g.name}</bdi> : g.name}
              <span className="small muted">{has(whole) ? t("everything") : some > 0 && t("{n} of {all}", { n: some, all: g.all.length })}</span>
            </summary>
            <label className="check-line">
              <input
                type="checkbox"
                checked={has(whole)}
                onChange={(e) => p.onChange([...p.tools.filter((x) => x.split(".")[0] !== g.area), ...(e.target.checked ? [whole] : [])])}
              />
              <strong>{g.whole}</strong>
            </label>
            {!has(whole) &&
              g.all.map(({ op, title }) => (
                <label key={op} className="check-line">
                  <input type="checkbox" checked={has(op)} onChange={(e) => set(op, e.target.checked)} />
                  <span>{title}</span>
                  <span className="mono small muted">{op}</span>
                </label>
              ))}
          </details>
        );
      })}
    </div>
  );
}

function Places(p: { d: AgentDefinition; onChange: (may: AgentDefinition["may"]) => void }) {
  const teams = useAll("access.teams", {}).data?.items ?? [];
  const repos = useAll("code.repositories", {}).data?.items ?? [];
  const may = p.d.may ?? {};
  const levels: Level[] = ["read", "write", "manage"];
  const chosen = (scope: string) => levels.findLast((l) => may[l]?.includes(scope)) ?? "";
  const set = (scope: string, level: string) =>
    p.onChange({ ...may, ...Object.fromEntries(levels.map((l) => [l, [...(may[l] ?? []).filter((s) => s !== scope), ...(l === level ? [scope] : [])]])) });
  const known = new Map(teams.map((x) => [x.scope as string, x.name]));
  for (const s of levels.flatMap((l) => may[l] ?? [])) if (!known.has(s)) known.set(s, repos.find((r) => s === `repo:${r.id}`)?.name ?? (s === "org" ? t("Organization") : s));
  return (
    <ul className="places">
      {[...known].map(([scope, name]) => (
        <li key={scope}>
          <span dir="auto">{name}</span>
          <select className="inline-select" aria-label={t("Access to {place}", { place: name })} value={chosen(scope)} onChange={(e) => set(scope, e.target.value)}>
            <option value="">{t("no access")}</option>
            {levels.map((l) => (
              <option key={l} value={l}>
                {levelNames[l]}
              </option>
            ))}
          </select>
        </li>
      ))}
    </ul>
  );
}

const handNames: [AgentHand, string][] = [
  ["read", t("Read and search files")],
  ["change", t("Change files, and push them where it may change code")],
  ["run", t("Run commands")],
  ["browse", t("Use a browser, and see its pages")],
];
const sizes: { value: MachineSize; name: string }[] = [
  { value: "small", name: t("Small: 2 processors, 4 GB") },
  { value: "medium", name: t("Medium: 4 processors, 8 GB") },
  { value: "large", name: t("Large: 8 processors, 16 GB") },
];
/** Without anything to do on it, there is no machine to describe. */
const withHands = (d: AgentDefinition, hands: AgentHand[]): Partial<AgentDefinition> => ({ hands, machine: hands.length > 0 ? (d.machine ?? {}) : {} });

const number = (text: string): number | null => (text.trim() === "" ? null : Number(text));

/** Other agents it can ask, by name (FAC-10). */
function Helpers(p: { d: AgentDefinition; onChange: (helpers: string[]) => void }) {
  const chosen = p.d.helpers ?? [];
  const known = (useRead("agents.list", {}).data?.items ?? []).filter((a) => !a.outside).map((a) => a.member.name);
  const all = [...new Set([...known, ...chosen])].filter((n) => n !== p.d.name);
  if (all.length === 0) return <p className="muted">{t("There are no other agents yet.")}</p>;
  return all.map((name) => <Tick key={name} label={<bdi>{name}</bdi>} value={chosen.includes(name)} onChange={(on) => p.onChange(on ? [...chosen, name] : chosen.filter((n) => n !== name))} />);
}

function Fields(p: { d: AgentDefinition; providers: Provider[]; problems: AgentProblem[]; onChange: (d: AgentDefinition) => void }) {
  const { d } = p;
  const hands = d.hands ?? [];
  const set = (more: Partial<AgentDefinition>) => p.onChange({ ...d, ...more });
  const programs = useRead("agent_programs.list", {}).data?.items ?? [];
  // What is still empty is no mistake yet. The form says so when it is sent.
  const problem = (field: string) => p.problems.find((x) => x.field === field)?.message;
  const wrong = (...fields: string[]) => p.problems.some((x) => fields.some((f) => x.field === f || x.field.startsWith(`${f}.`)));
  const uses = [...new Set((d.tools ?? []).map((x) => x.split(".")[0] ?? x))].map((a) => (a.startsWith("@") ? t("Connected service") : areaName(a)));
  const reach = new Set([...(d.may?.read ?? []), ...(d.may?.write ?? []), ...(d.may?.manage ?? [])]).size;
  const sizeNow = sizes.find((x) => x.value === (d.machine?.size ?? "small"))?.name ?? "";
  const models = p.providers.flatMap((x) => x.models.map((m) => ({ value: m.name, name: m.title || m.name, by: x.name })));
  const model = (field: "model" | "fallback", none: string) => (id: string) => (
    <select id={id} value={d[field] ?? ""} onChange={(e) => set({ [field]: e.target.value || null })}>
      <option value="">{none}</option>
      {d[field] && !models.some((m) => m.value === d[field]) && <option value={d[field]}>{d[field]}</option>}
      {models.map((m) => (
        <option key={`${m.by} ${m.value}`} value={m.value}>
          {m.name} ({m.by})
        </option>
      ))}
    </select>
  );
  const limit = (field: "dollars" | "dollars_a_month" | "requests", least: string, step: string) => (id: string) => (
    <input id={id} type="number" min={least} step={step} value={d.limits?.[field] ?? ""} onChange={(e) => set({ limits: { ...d.limits, [field]: number(e.target.value) } })} />
  );
  return (
    <div className="agent-fields">
      <Labelled label={t("Name")} problem={d.name ? problem("name") : undefined}>
        {(id) => <input id={id} dir="auto" required maxLength={60} value={d.name} onChange={(e) => set({ name: e.target.value })} />}
      </Labelled>
      <Labelled label={t("What it is for")} hint={t("One sentence, for people who choose an agent.")} problem={problem("about")}>
        {(id) => <input id={id} dir="auto" value={d.about ?? ""} onChange={(e) => set({ about: e.target.value })} />}
      </Labelled>
      <Labelled label={t("Instructions")} hint={t("How it should work, in plain words. It reads this before every task. The task itself comes from the workflow.")} problem={d.instructions ? problem("instructions") : undefined}>
        {(id) => <textarea id={id} dir="auto" required rows={10} value={d.instructions ?? ""} onChange={(e) => set({ instructions: e.target.value })} />}
      </Labelled>
      <Part title={t("What it thinks with")} now={[models.find((m) => m.value === d.model)?.name ?? d.model ?? t("The first one connected"), effortNames[d.effort ?? "medium"]].join(" · ")} wrong={wrong("model", "fallback")}>
      <div className="agents-side-by-side">
        <Labelled label={t("Model")} problem={problem("model")}>
          {model("model", t("The first one connected"))}
        </Labelled>
        <Labelled label={t("If that does not answer")} problem={problem("fallback")}>
          {model("fallback", t("It stops"))}
        </Labelled>
        <Labelled label={t("How much it thinks")}>
          {(id) => (
            <select id={id} value={d.effort ?? "medium"} onChange={(e) => set({ effort: e.target.value as Effort })}>
              {Object.entries(effortNames).map(([value, name]) => (
                <option key={value} value={value}>
                  {name}
                </option>
              ))}
            </select>
          )}
        </Labelled>
      </div>
      </Part>
      <Part title={t("What it can use")} now={uses.length > 0 ? list(uses) : t("Nothing yet")} wrong={wrong("tools")}>
        <p className="hint">{t("Give it only what its work needs. It is told when something is refused.")}</p>
        <Tools tools={d.tools ?? []} onChange={(tools) => set({ tools })} />
        {problem("tools") && <p className="refusal">{problem("tools")}</p>}
      </Part>
      <Part title={t("A machine of its own")} now={hands.length > 0 ? sizeNow : t("None")} wrong={wrong("program", "machine")}>
        <p className="hint">{t("An isolated container, only while it needs one. It reaches no address that its workflow does not name.")}</p>
        {handNames.map(([hand, name]) => (
          <Tick key={hand} label={name} value={hands.includes(hand)} onChange={(on) => set(withHands(d, on ? [...hands, hand] : hands.filter((h) => h !== hand)))} />
        ))}
        {hands.length > 0 && (
          <div className="agents-side-by-side">
            <Line label={t("Container image")} hint={t("With the programs it needs. The usual one if left empty.")} mono value={d.machine?.image ?? ""} onChange={(image) => set({ machine: { ...d.machine, image: image || null } })} />
            <Choose label={t("Size")} value={d.machine?.size ?? "small"} options={sizes} onChange={(size) => set({ machine: { ...d.machine, size } })} />
          </div>
        )}
        {programs.length > 0 && hands.includes("run") && (
          <Choose
            label={t("Program that does the work")}
            value={d.program ?? ""}
            options={[{ value: "", name: t("The built-in one") }, ...programs.map((x) => ({ value: x.name, name: x.name }))]}
            onChange={(program) => set({ program: program || null })}
          />
        )}
        {problem("program") && <p className="refusal">{problem("program")}</p>}
        {problem("machine") && <p className="refusal">{problem("machine")}</p>}
      </Part>
      <Part id="where" title={t("Where")} now={reach > 0 ? plural(reach, { one: "{n} place", other: "{n} places" }) : t("Nowhere yet")} wrong={wrong("may")}>
        <Places d={d} onChange={(may) => set({ may: may ?? {} })} />
        <details>
          <summary>{t("After it read something from outside")}</summary>
          <p className="hint">{t("What it can still change then, when it was given a task directly. In a workflow, the workflow says.")}</p>
          <Tools tools={d.may?.when_untrusted ?? []} onChange={(when_untrusted) => set({ may: { ...d.may, when_untrusted } })} />
          {problem("may.when_untrusted") && <p className="refusal">{problem("may.when_untrusted")}</p>}
        </details>
      </Part>
      <Part title={t("Memory")} now={d.memory ? t("Keeps what it learns") : t("Forgets after each task")}>
        <Tick label={t("Keeps what it learns for later tasks")} value={d.memory ?? false} onChange={(memory) => set({ memory })} />
        <p className="hint">{t("On its page, people see, correct and remove what it remembers from places that they can read.")}</p>
      </Part>
      <Part title={t("Who can help it")} now={d.helpers?.length ? list(d.helpers) : t("Nobody")} wrong={wrong("helpers")}>
        <p className="hint">{t("It can give parts of its work to these agents. They can do no more than it can, and what they cost counts as its own.")}</p>
        <Helpers d={d} onChange={(helpers) => set({ helpers })} />
        {problem("helpers") && <p className="refusal">{problem("helpers")}</p>}
      </Part>
      <Part title={t("Limits")} now={d.limits?.dollars != null ? t("At most {n} dollars for a task", { n: d.limits.dollars }) : t("As the workflow allows")} wrong={wrong("limits")}>
        <div className="agents-side-by-side">
          <Labelled label={t("One task, in dollars")} problem={problem("limits.dollars")}>
            {limit("dollars", "0", "any")}
          </Labelled>
          <Labelled label={t("30 days, in dollars")} problem={problem("limits.dollars_a_month")}>
            {limit("dollars_a_month", "0", "any")}
          </Labelled>
          <Labelled label={t("Requests to its model in one task")} problem={problem("limits.requests")}>
            {limit("requests", "1", "1")}
          </Labelled>
        </div>
        <p className="hint">{t("Work pauses before a limit is passed, and can go on once it is raised.")}</p>
      </Part>
    </div>
  );
}

/** The form goes with the text it came from, so that comments and order in it stay. */
type Draft = { by: "form"; definition: AgentDefinition; text?: string } | { by: "text"; text: string };
const given = (d: Draft) => (d.by === "text" ? { text: d.text } : { definition: d.definition, ...(d.text === undefined ? {} : { text: d.text }) });

/** The form and the text of one agent. What is changed in one is worked out for the other by the server. */
function Editor(p: { agent?: string; version?: number; start: Draft; onDone: (agent: string) => void; onCancel: () => void }) {
  // The version too: what was begun on an earlier one must not silently replace a later one.
  const kept = useKept(`agent ${p.agent ?? "new"}`, { draft: p.start, version: p.version });
  const { draft, version } = kept.value;
  const setDraft = (draft: Draft) => kept.setValue((now) => ({ ...now, draft }));
  // Asked about a little after the last key, not after each.
  const [asked, setAsked] = useState(draft);
  useEffect(() => {
    const timer = setTimeout(() => setAsked(draft), 250);
    return () => clearTimeout(timer);
  }, [draft]);
  const checked = useRead("agents.check", given(asked)).data;
  const providers = useRead("providers.list", {}).data?.items ?? [];
  const current = asked === draft ? checked : undefined;
  const problems = (checked?.problems ?? []).map((x) => ({ ...x, message: fromServer(x.message) }));
  // Someone may ask for the other one before the server has worked it out. It opens once it has.
  const [wanted, setWanted] = useState<Draft["by"]>();
  const show = (by: Draft["by"]) => {
    setAsked(draft);
    setWanted(by);
  };
  useEffect(() => {
    if (!wanted || !current) return;
    if (wanted === "text" && draft.by === "form") setDraft({ by: "text", text: current.text });
    if (wanted === "form" && draft.by === "text" && current.definition) setDraft({ by: "form", definition: current.definition, text: draft.text });
    setWanted(undefined);
  }, [wanted, current, draft]);
  // Written from what someone said, it is shown the way they were looking at it.
  const take = (text: string) => {
    const by = draft.by;
    const next: Draft = { by: "text", text };
    setDraft(next);
    setAsked(next);
    setWanted(by);
  };
  const isBlank = draft.by === "form" ? !draft.definition.name && !draft.definition.instructions : !draft.text.trim();
  return (
    <>
      {kept.back && <HereAgain onStartOver={kept.startOver} />}
      <Describe what="agent" isNew={isBlank} text={draft.by === "text" ? draft.text : (current?.text ?? draft.text ?? "")} onText={take} />
      <div className="switch" role="group" aria-busy={!current} aria-label={t("How to edit")}>
        <button type="button" className="button" aria-pressed={draft.by === "form"} disabled={draft.by === "text" && current !== undefined && !current.definition} onClick={() => show("form")}>
          {t("Form")}
        </button>
        <button type="button" className="button" aria-pressed={draft.by === "text"} onClick={() => show("text")}>
          {t("Text")}
        </button>
      </div>
      {!p.agent && <BeginsWith />}
      <Form
        op="agents.save"
        submit={p.agent ? t("Save") : t("Create agent")}
        {...(p.agent && version !== undefined ? { editing: { subject: `member:${p.agent}`, version } } : {})}
        input={() => ({ ...(p.agent ? { agent: p.agent } : {}), ...given(draft) })}
        onDone={(x) => {
          kept.sent();
          p.onDone(x.agent.id);
        }}
        onCancel={p.onCancel}
      >
        {draft.by === "form" ? (
          <Fields d={draft.definition} providers={providers} problems={problems} onChange={(definition) => setDraft({ ...draft, definition })} />
        ) : (
          <div className="field">
            <label htmlFor="agent-text">{t("The agent as text")}</label>
            <textarea id="agent-text" className="mono source" dir="ltr" rows={24} spellCheck={false} value={draft.text} onChange={(e) => setDraft({ by: "text", text: e.target.value })} />
            {problems.length > 0 && (
              <ul className="problems" role="status">
                {problems.map((x) => (
                  <li key={`${x.field} ${x.message}`}>{x.line ? t("Line {n}: {what}", { n: x.line, what: x.message }) : x.message}</li>
                ))}
              </ul>
            )}
          </div>
        )}
      </Form>
    </>
  );
}

const blank: AgentDefinition = { name: "", instructions: "", tools: [], may: {}, limits: { dollars: 5 }, memory: true };

export function NewAgent() {
  const go = useNavigate();
  const models = useRead("providers.list", {});
  return (
    <Page title={t("New agent")} crumbs={[{ name: t("Agents"), to: "/agents/all" }]} actions={<Another />}>
      <Loaded read={models}>{() => <Editor start={{ by: "form", definition: blank }} onDone={(id) => void go(`/agents/a/${id}`)} onCancel={() => void go("/agents/all")} />}</Loaded>
    </Page>
  );
}

export function EditAgent() {
  const { id = "" } = useParams();
  const go = useNavigate();
  const read = useRead("agents.get", { agent: id });
  const back = () => void go(`/agents/a/${id}`);
  return (
    <Page title={read.data?.member.name ?? t("Edit agent")} crumbs={[{ name: t("Agents"), to: "/agents/all" }]}>
      <Loaded read={read}>
        {(x) =>
          x.agent && x.text ? (
            <Editor agent={id} version={x.at} start={{ by: "form", definition: x.agent.definition, text: x.text }} onDone={back} onCancel={back} />
          ) : (
            <Notice title={t("This agent cannot be edited here")}>{t("It works outside Plumbline, or it has access to places you cannot see.")}</Notice>
          )
        }
      </Loaded>
    </Page>
  );
}
