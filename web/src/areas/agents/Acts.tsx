// What an action of a workflow does, and what it can say from what happened before it.
import { useState } from "react";
import { type Shape, titleOf, useAll, useCatalog } from "../../api/client";
import { type ActStep, type OpName, type Scope, type WorkflowDefinition, ops } from "../../api/ops.gen";
import { fromServer, t } from "../../text";
import { type Option, Picker, usePlaces } from "../../ui";
import { Anything, Choose, Line } from "./fields";
import { type Step, allow, before, change } from "./graph";
import { areaName, areas } from "./tools";

const SAY = "chat.post";
/** What an event is about, such as a ticket. Written there, it is in its discussion. */
const SUBJECT = "{{ event.subject }}";
export const newMessage = (): Partial<Step> => ({ act: { op: SAY, input: { conversation: "", text: "" } } });
export const isMessage = (s: Step): boolean => s.act?.op === SAY;

type Props = { place: Scope; definition: WorkflowDefinition; step: Step; act: ActStep; problem: (field: string) => string | undefined; onChange: (definition: WorkflowDefinition) => void };
const inputOf = (act: ActStep) => (act.input ?? {}) as Record<string, unknown>;

/** Changes the action, and lets the workflow do it there, because it can do nothing that it does not name. */
function useSet(p: Props) {
  return (input: Record<string, unknown>, place?: string, instead?: string, level: "read" | "write" = "write", name = p.step.name) => {
    const { definition: d, step, act } = p;
    const next = { ...d, steps: change(d.steps ?? [], step.id, { ...step, ...(name ? { name } : {}), act: { ...act, input } }) };
    p.onChange(place && (place !== p.place || level === "write") ? allow(next, place, level, instead) : next);
  };
}

/** A message, said to a channel or in the discussion of what started the workflow. */
export function Tells(p: Props) {
  const { definition: d, act } = p;
  const input = inputOf(act);
  const set = useSet(p);
  const channels = useAll("chat.channels", {}).data?.items.filter((c) => c.name) ?? [];
  const to = String(input.conversation ?? "");
  // Until someone calls it something else, it is called by who hears it.
  const tell = (conversation: string) => {
    const channel = channels.find((c) => `channel:${c.id}` === conversation);
    return channel ? t("Tell #{channel}", { channel: channel.name }) : t("Message");
  };
  const { name } = p.step;
  const isOwn = name && name !== tell(to) && name.replace(/ \d+$/, "") !== t("Message");
  const hasSubject = (d.on ?? []).some((x) => /^(ticket|pull|run)\./.test(x.event ?? ""));
  return (
    <>
      <Choose
        label={t("To")}
        value={to}
        options={[...(hasSubject || to === SUBJECT ? [{ value: SUBJECT, name: t("The discussion of what started it") }] : []), ...channels.map((c) => ({ value: `channel:${c.id}`, name: `#${c.name}` }))]}
        onChange={(conversation) => set({ ...input, conversation }, conversation === SUBJECT ? p.place : conversation, to, "write", isOwn ? name : tell(conversation))}
      />
      <Line label={t("What to say")} rows={4} required value={String(input.text ?? "")} problem={input.text ? p.problem("act.input") : undefined} onChange={(text) => set({ ...input, text })} />
    </>
  );
}

const isText = (x: Shape | undefined) => x?.type === "string" || (Array.isArray(x?.type) && x.type.includes("string"));

export function Action(p: Props) {
  const { act } = p;
  const catalog = useCatalog().data;
  const shape = catalog?.ops.find((o) => o.name === act.op)?.input;
  const input = inputOf(act);
  const [more, setMore] = useState<string[]>([]);
  const names = Object.keys(shape?.properties ?? {});
  const shown = names.filter((n) => shape?.required?.includes(n) || n in input || more.includes(n));
  const left = names.filter((n) => !shown.includes(n));
  const options: Option[] = areas.flatMap(({ area, all }) => all.map((op) => ({ value: op, name: `${areaName(area)}: ${titleOf(op)}`, note: op, also: fromServer(ops[op].about) })));
  const setAll = useSet(p);
  const set = (name: string, value: unknown, place?: string, instead?: string) => {
    const { [name]: _, ...rest } = input;
    setAll(value === undefined ? rest : { ...rest, [name]: value }, place, instead, act.op in ops && ops[act.op as OpName].query ? "read" : "write");
  };
  const places = usePlaces();
  const chosen = options.find((o) => o.value === act.op);
  const pick = (op: string) => p.onChange({ ...p.definition, steps: change(p.definition.steps ?? [], p.step.id, { ...p.step, act: { op: op as OpName, input: {} } }) });
  return (
    <>
      <div className="agents-chosen">
        {act.op && <p>{chosen?.name ?? <span className="mono">{act.op}</span>}</p>}
        <Picker label={act.op ? t("Choose another action") : t("What to do")} options={options} onPick={pick} />
        {act.op && p.problem("act.op") && <p className="refusal">{p.problem("act.op")}</p>}
      </div>
      {shown.map((n) => {
        const value = input[n];
        // A team or a repository is chosen by its name. One that a step works out is written.
        if ((n === "team" || n === "repo") && (value === undefined || places.some((x) => x.value === `${n}:${value}`))) {
          const is = `${n}:`;
          return <Choose key={n} label={n === "team" ? t("Team") : t("Repository")} value={value === undefined ? "" : `${is}${value}`} options={places.filter((x) => x.value.startsWith(is))} onChange={(place) => set(n, place.slice(is.length), place, value === undefined ? undefined : `${is}${value}`)} />;
        }
        return <Anything key={`${act.op} ${n}`} label={n.replaceAll("_", " ")} hint={shape?.properties?.[n]?.description} text={isText(shape?.properties?.[n])} required={shape?.required?.includes(n) ?? false} value={value} onChange={(v) => set(n, v)} />;
      })}
      {left.length > 0 && <Picker label={t("Say more")} options={left.map((n) => ({ value: n, name: n.replaceAll("_", " "), ...(shape?.properties?.[n]?.description ? { note: shape.properties[n]?.description ?? "" } : {}) }))} onPick={(n) => setMore([...more, n])} />}
      {p.problem("act.input") && <p className="refusal">{p.problem("act.input")}</p>}
    </>
  );
}

/** A text with values in it, for people to read. */
export const sayValues = (text: string, steps: Step[]): string =>
  text.replace(/\{\{\s*(.*?)\s*\}\}/g, (_, value: string) => {
    if (value === "event.subject") return t("what started it");
    const step = steps.find((s) => value === `steps.${s.id}.output.summary`);
    return step ? t("what {step} reported", { step: step.name || step.id }) : "…";
  });

/** What an event is about, by the first part of its kind. */
const about: Record<string, string> = { ticket: t("The ticket"), pull: t("The pull request"), run: t("The run"), message: t("Where it was written") };

/** The values this step can use, to put where the cursor was. */
export function Usable(p: { definition: WorkflowDefinition; step: Step; put: (text: string) => void }) {
  const catalog = useCatalog().data;
  const d = p.definition;
  const kinds = [...new Set((d.on ?? []).map((x) => x.event).filter((e): e is string => Boolean(e)))];
  const data = kinds.flatMap((k) => Object.keys(catalog?.events.find((e) => e.kind === k)?.data.properties ?? {}));
  const earlier = before(d.steps ?? [], p.step.id);
  const subject = [...new Set(kinds.map((k) => about[k.split(".")[0] ?? ""] ?? t("What it is about")))].join(" / ");
  // Those that most steps want have a name. The others are called what they are called in the text.
  const first: [string, string][] = [
    ...(kinds.length ? ([["event.subject", subject]] as [string, string][]) : []),
    ...(d.steps ?? [])
      .filter((s) => earlier.has(s.id))
      .map((s): [string, string] => {
        const name = s.name || s.id;
        if (s.agent) return [`steps.${s.id}.output.summary`, t("What {step} reported", { step: name })];
        if (s.ask) return [`steps.${s.id}.output.answer`, t("The answer to {step}", { step: name })];
        return [`steps.${s.id}.output`, t("What came of {step}", { step: name })];
      }),
    ...(d.inputs ?? []).map((i): [string, string] => [`inputs.${i.name}`, i.about || i.name]),
    ...(p.step.each != null ? ([["each", t("Each of them")]] as [string, string][]) : []),
  ];
  const rest = kinds.length ? ["event.actor", "event.by", ...new Set(data.map((x) => `event.data.${x}`))] : [];
  if (first.length + rest.length === 0) return null;
  const one = (value: string, name: string, mono: boolean) => (
    <button key={value} type="button" className={mono ? "button mono" : "button"} title={value} onClick={() => p.put(`{{ ${value} }}`)}>
      <bdi>{name}</bdi>
    </button>
  );
  return (
    <div className="usable-all">
      {first.length > 0 && (
        <div className="usable" role="group" aria-label={t("Put in")}>
          <span className="muted small" aria-hidden="true">
            {t("Put in")}
          </span>
          {first.map(([value, name]) => one(value, name, false))}
        </div>
      )}
      {rest.length > 0 && (
        <details>
          <summary>{t("More values")}</summary>
          <p className="hint">{t("Choose one to put it where you were typing.")}</p>
          <div className="usable">{rest.map((x) => one(x, x, true))}</div>
        </details>
      )}
    </div>
  );
}
