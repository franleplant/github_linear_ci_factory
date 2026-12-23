// Making and changing a workflow, as a drawing or as text. Both are always the same workflow
// (WF-1, WF-4). `WorkflowBuilder` can stand on any page that knows which workflow it is about.
import { FlaskConical } from "lucide-react";
import { useEffect, useState } from "react";
import { Link, useNavigate, useParams } from "react-router";
import { useAll, useRead } from "../../api/client";
import type { Scope, WorkflowDefinition, WorkflowProblem } from "../../api/ops.gen";
import { fromServer, plural, t } from "../../text";
import { Act, Form, Loaded, Notice, Page, StatusMark, WithNames } from "../../ui";
import { Canvas } from "./Canvas";
import { Describe } from "./Describe";
import { Choose } from "./fields";

type Props = {
  place: Scope;
  /** What to begin with. Empty for a new one. */
  text: string;
  definition: WorkflowDefinition;
  /** The workflow being changed, and its version now. */
  workflow?: { id: string; version: number };
  onDone: (workflow: string) => void;
  onCancel: () => void;
};
const empty = (name: string): WorkflowDefinition => ({ name, on: [], steps: [] });

/** A drawing goes with the text it came from, so that comments and order in it stay. */
type Draft = { by: "drawing"; definition: WorkflowDefinition; from: string } | { by: "text"; text: string };

export function WorkflowBuilder(p: Props) {
  const [draft, setDraft] = useState<Draft>({ by: "drawing", definition: p.definition, from: p.text });
  // Asked about a little after the last change, not after each.
  const [asked, setAsked] = useState(draft);
  useEffect(() => {
    const timer = setTimeout(() => setAsked(draft), 250);
    return () => clearTimeout(timer);
  }, [draft]);
  const drawn = asked.by === "drawing";
  const written = useRead("workflows.rewrite", { place: p.place, text: drawn ? asked.from : "", definition: drawn ? asked.definition : empty("") }, drawn);
  const text = asked.by === "text" ? asked.text : written.data?.text;
  const checked = useRead("workflows.check", { place: p.place, text: text ?? "" }, text !== undefined);
  const current = asked === draft && text !== undefined && checked.data ? { text, ...checked.data } : undefined;

  // What was found last stays on screen while the next answer is on its way.
  const [found, setFound] = useState<{ problems: WorkflowProblem[]; abilities: string[] }>({ problems: [], abilities: [] });
  useEffect(() => {
    if (checked.data)
      setFound({
        problems: checked.data.problems.map((x) => ({ ...x, message: fromServer(x.message) })),
        abilities: checked.data.abilities.map(fromServer),
      });
  }, [checked.data]);

  // Someone may ask for the other one before the server has worked it out. It opens once it has.
  const [wanted, setWanted] = useState<Draft["by"]>();
  useEffect(() => {
    if (!wanted || !current) return;
    if (wanted === "text" && draft.by === "drawing") setDraft({ by: "text", text: current.text });
    if (wanted === "drawing" && draft.by === "text" && current.definition) setDraft({ by: "drawing", definition: current.definition, from: draft.text });
    setWanted(undefined);
  }, [wanted, current, draft]);
  const show = (by: Draft["by"]) => {
    setAsked(draft);
    setWanted(by);
  };
  // Written from what someone said, it is shown the way they were looking at it.
  const take = (text: string) => {
    const by = draft.by;
    const next: Draft = { by: "text", text };
    setDraft(next);
    setAsked(next);
    setWanted(by);
  };
  const isBlank = draft.by === "drawing" ? !draft.definition.steps?.length && !draft.definition.on?.length : !draft.text.trim();
  const unreadable = draft.by === "text" && current !== undefined && !current.definition;
  return (
    <div className="making">
      <Describe what="workflow" place={p.place} isNew={isBlank} text={draft.by === "text" ? draft.text : (current?.text ?? draft.from)} onText={take} />
      <div className="making-head">
        <div className="switch" role="group" aria-busy={!current} aria-label={t("How to edit")}>
          <button type="button" className="button" aria-pressed={draft.by === "drawing"} disabled={unreadable} onClick={() => show("drawing")}>
            {t("Drawing")}
          </button>
          <button type="button" className="button" aria-pressed={draft.by === "text"} onClick={() => show("text")}>
            {t("Text")}
          </button>
        </div>
        <span role="status">
          {found.problems.length > 0 ? (
            <StatusMark mark="warn" tone="wait">
              {plural(found.problems.length, { one: "{n} thing to put right", other: "{n} things to put right" })}
            </StatusMark>
          ) : (
            current && (
              <StatusMark mark="done" tone="good">
                {t("No mistakes")}
              </StatusMark>
            )
          )}
        </span>
        {p.workflow && current && found.problems.length === 0 && (
          <Link className="button quiet" to={`/workflows/w/${p.workflow.id}/test`} state={{ text: current.text }}>
            <FlaskConical aria-hidden="true" />
            {t("Test this")}
          </Link>
        )}
      </div>
      {draft.by === "drawing" ? (
        <Canvas place={p.place} definition={draft.definition} problems={found.problems} onChange={(definition) => setDraft({ ...draft, definition })} />
      ) : (
        <div className="field">
          <label htmlFor="workflow-text">{t("The workflow as text")}</label>
          <textarea id="workflow-text" className="mono source" dir="ltr" rows={28} spellCheck={false} value={draft.text} onChange={(e) => setDraft({ by: "text", text: e.target.value })} />
        </div>
      )}
      {found.problems.length > 0 && (
        <ul className="problems">
          {found.problems.map((x) => (
            <li key={`${x.step} ${x.field} ${x.message}`}>{x.line ? t("Line {n}: {what}", { n: x.line, what: x.message }) : x.step != null ? t("Step {n}, {field}: {what}", { n: x.step + 1, field: x.field, what: x.message }) : x.field ? t("{field}: {what}", { field: x.field, what: x.message }) : x.message}</li>
          ))}
        </ul>
      )}
      {found.abilities.length > 0 && (
        <details>
          <summary>{t("What it could do")}</summary>
          <ul>
            {found.abilities.map((a) => (
              <li key={a}>
                <WithNames text={a} />
              </li>
            ))}
          </ul>
        </details>
      )}
      <Form
        op="workflows.save"
        submit={p.workflow ? t("Save") : t("Create workflow")}
        {...(p.workflow ? { editing: { subject: `workflow:${p.workflow.id}`, version: p.workflow.version } } : {})}
        input={() => ({ ...(p.workflow ? { workflow: p.workflow.id } : { place: p.place }), text: draft.by === "text" ? draft.text : (current?.text ?? "") })}
        onDone={(w) => p.onDone(w.id)}
        onCancel={p.onCancel}
      >
        {draft.by === "drawing" && !current ? <p className="small muted">{t("Its text is being worked out.")}</p> : null}
      </Form>
    </div>
  );
}

export function NewWorkflow() {
  const go = useNavigate();
  const teams = useAll("access.teams", {});
  const [place, setPlace] = useState<Scope>();
  return (
    <Page title={t("New workflow")} wide crumbs={[{ name: t("Agents"), to: "/agents" }]}>
      <Loaded read={teams} empty={(x) => x.items.length === 0 && <Notice title={t("There is no team yet")}>{t("A workflow belongs to a team or a repository. Create a team first.")}</Notice>}>
        {(x) => {
          const at = place ?? x.items[0]?.scope;
          return (
            at && (
              <>
                <div className="narrow">
                  <Choose label={t("Where it belongs")} value={at} options={x.items.map((i) => ({ value: i.scope, name: i.name }))} onChange={setPlace} />
                </div>
                <WorkflowBuilder place={at} text="" definition={empty("")} onDone={(id) => void go(`/agents/w/${id}`)} onCancel={() => void go("/agents")} />
              </>
            )
          );
        }}
      </Loaded>
    </Page>
  );
}

export function OneWorkflow() {
  const { id = "" } = useParams();
  const go = useNavigate();
  const read = useRead("workflows.get", { workflow: id });
  const w = read.data?.workflow;
  return (
    <Page
      title={w?.name ?? t("Workflow")}
      wide
      crumbs={[{ name: t("Agents"), to: "/agents" }]}
      actions={w && (w.status === "on" ? <Act op="workflows.pause" input={{ workflow: id }} /> : <Act op="workflows.turn_on" input={{ workflow: id }} primary />)}
    >
      <Loaded read={read}>
        {(x) =>
          x.workflow.path ? (
            <Notice title={t("This workflow is kept with the code")}>{t("Change it in {path}, with a pull request.", { path: x.workflow.path })}</Notice>
          ) : (
            <WorkflowBuilder key={x.version.number} place={x.workflow.place} workflow={{ id, version: x.at }} text={x.version.text} definition={x.version.definition} onDone={() => undefined} onCancel={() => void go("/agents")} />
          )
        }
      </Loaded>
    </Page>
  );
}
