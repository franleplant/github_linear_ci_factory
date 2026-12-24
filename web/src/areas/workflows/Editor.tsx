// Writing a workflow as text, with help while writing (WF-4, WF-6).
import { type Completion, type CompletionContext, type CompletionResult, autocompletion, closeBrackets, closeBracketsKeymap, completionKeymap } from "@codemirror/autocomplete";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { HighlightStyle, StreamLanguage, syntaxHighlighting } from "@codemirror/language";
import { toml } from "@codemirror/legacy-modes/mode/toml";
import { lintGutter, lintKeymap, setDiagnostics } from "@codemirror/lint";
import { unifiedMergeView } from "@codemirror/merge";
import { Compartment, EditorState } from "@codemirror/state";
import { EditorView, highlightActiveLine, highlightActiveLineGutter, keymap, lineNumbers } from "@codemirror/view";
import { tags } from "@lezer/highlight";
import { useEffect, useMemo, useRef } from "react";
import { useAll, useRead } from "../../api/client";
import { type OpName, type WorkflowProblem, events, ops } from "../../api/ops.gen";
import { fromServer, t } from "../../text";
import { useMembers } from "../../ui";
import { usePlaces } from "./common";
import { type Schema, fieldsOf, lineOf, spot, starting } from "./toml";

const colors = HighlightStyle.define([
  { tag: tags.comment, class: "code-comment" },
  { tag: [tags.string, tags.special(tags.string)], class: "code-string" },
  { tag: [tags.atom, tags.number, tags.bool], class: "code-value" },
  { tag: [tags.propertyName, tags.definition(tags.propertyName)], class: "code-name" },
]);
const look = [EditorView.lineWrapping, lineNumbers(), StreamLanguage.define(toml), syntaxHighlighting(colors)];

const clouds: Completion[] = [
  { label: "sts.amazonaws.com", detail: "AWS" },
  { label: "https://iam.googleapis.com/projects/NUMBER/locations/global/workloadIdentityPools/POOL/providers/PROVIDER", detail: "Google Cloud" },
  { label: "api://AzureADTokenExchange", detail: "Azure" },
];

/** What the runner program can be on. Any other kind is a group of somebody's own machines. */
const kinds: Completion[] = [
  { label: "linux-x86_64", detail: "Intel, AMD" },
  { label: "linux-arm64", detail: "Arm" },
  { label: "macos-arm64", detail: "Apple" },
  { label: "macos-x86_64", detail: "Intel" },
  { label: "windows-x86_64", detail: "Intel, AMD" },
];

type Values = Record<string, () => Completion[]>;
/** What exists here that a field can name, by the field's path. */
function useValues(place: string, writes: boolean): Values {
  const secrets = useAll("secrets.list", { place }).data?.items;
  const targets = useRead("targets.list", { place }).data?.targets;
  const others = useAll("workflows.list", {}).data?.items;
  const machines = useAll("machines.list", {}, writes).data?.items;
  const components = useRead("components.list", {}, writes).data?.items;
  const agents = useRead("agents.list", {}, writes).data?.items;
  const channels = useAll("chat.channels", {}, writes).data?.items;
  const members = useMembers();
  const places = usePlaces();
  // Those that repositories offer, and those on tickets. The first page is enough for a suggestion.
  const labels = useRead("tickets.labels", {}, writes).data;
  const team = (place.startsWith("team:") ? place : places.find((x) => x.scope.startsWith("team:"))?.scope)?.slice("team:".length);
  const tickets = useRead("tickets.list", { team: team ?? "", limit: 500 }, writes && Boolean(team)).data?.items;
  return useMemo(() => {
    const secret = () => (secrets ?? []).map((s) => ({ label: s.name, detail: s.target ? t("of {target}", { target: s.target }) : "" }));
    const target = () => (targets ?? []).map((x) => ({ label: x.target.name, detail: x.target.url ?? "" }));
    const event = () => Object.entries(events).map(([label, about]) => ({ label, info: t(about) }));
    const where = () => places.map((p) => ({ label: p.scope, detail: p.name }));
    const member = () => [...members.values()].filter((m) => m.active).map((m) => ({ label: m.id, detail: m.name, displayLabel: m.name }));
    // Those built in, and the groups of machines that work for this place.
    const machine = () => {
      const here = (machines ?? []).map((m) => m.machine).filter((m) => m.place === "org" || m.place === place);
      const groups = [...new Set(here.map((m) => m.group))].filter(Boolean).sort();
      return [...kinds, ...groups.map((label) => ({ label, detail: here.filter((m) => m.group === label).map((m) => m.name).join(", ") }))];
    };
    const own = (scope: string) => () => places.filter((p) => p.scope.startsWith(scope)).map((p) => ({ label: p.scope.slice(scope.length), detail: p.name }));
    return {
      "on.event": event,
      "steps.wait.event": event,
      "on.place": where,
      "may.read": where,
      "may.write": where,
      "may.manage": where,
      "on.signed_with": secret,
      "may.secrets": secret,
      "steps.secrets": secret,
      "may.prove": () => clouds,
      "may.deploy": target,
      "steps.deploy.to": target,
      "steps.ask.of": member,
      "steps.machines": machine,
      "may.directly": machine,
      "steps.act.op": () => (Object.keys(ops) as OpName[]).filter((o) => !ops[o].query).map((label) => ({ label, detail: t(ops[label].title), info: t(ops[label].about) })),
      "steps.act.input.conversation": () => (channels ?? []).filter((c) => c.name).map((c) => ({ label: `channel:${c.id}`, detail: c.purpose, displayLabel: `#${c.name}` })),
      "steps.act.input.team": own("team:"),
      "steps.act.input.repo": own("repo:"),
      "steps.workflow.id": () => (others ?? []).map((w) => ({ label: w.id, detail: w.name, displayLabel: w.name })),
      "steps.uses": () => (components ?? []).filter((c) => c.as_step).map((c) => ({ label: `${c.id}@${c.version}`, detail: c.name, info: c.about })),
      "steps.agent.agent": () => (agents ?? []).filter((a) => !a.outside).map((a) => ({ label: a.member.id, detail: a.member.name, displayLabel: a.member.name, info: a.about })),
      "steps.act.input.labels": () => [...new Set([...(labels ?? []).map((l) => l.name), ...(tickets ?? []).flatMap((x) => x.labels)])].sort().map((label) => ({ label })),
      "on.zone": () => Intl.supportedValuesOf("timeZone").map((label) => ({ label })),
    };
  }, [secrets, targets, others, machines, components, agents, labels, tickets, channels, members.size, places.length]);
}

function suggest(schema: Schema | undefined, values: Values) {
  return (c: CompletionContext): CompletionResult | null => {
    const before = c.state.sliceDoc(0, c.pos);
    const s = spot(before);
    if (!c.explicit && !s.typed && !s.inText) return null;
    const from = c.pos - s.typed.length;
    if (s.table === "[") {
      const tables = ["[steps]]", "limits]", "may]", "[on]]", "[inputs]]"];
      return { from, options: tables.map((label) => ({ label, type: "keyword" })), validFor: /^\[?\w*$/ };
    }
    if (s.key === undefined) {
      const fields = schema ? fieldsOf(schema, s.table) : {};
      const has = new Set(before.slice(before.lastIndexOf("\n[") + 1).match(/^\s*[\w-]+(?=\s*=)/gm)?.map((x) => x.trim()));
      const options = Object.entries(fields)
        .filter(([name]) => !has.has(name) || s.table !== "steps")
        .map(([name, f]): Completion => {
          const [open, close] = starting(f);
          return {
            label: name,
            type: "property",
            info: t(f.about),
            apply: (view, _, a, b) => {
              const text = `${name} = ${open}`;
              view.dispatch({ changes: { from: a, to: b, insert: text + close }, selection: { anchor: a + text.length } });
            },
          };
        });
      return { from, options, validFor: /^[\w-]*$/ };
    }
    const path = `${s.table}.${s.key}`.replace(/^\./, "");
    const field = schema ? fieldsOf(schema, s.table)[s.key] : undefined;
    let options: Completion[] = values[path]?.() ?? field?.values?.map((label) => ({ label })) ?? [];
    if (path === "steps.needs" || path === "steps.take") options = [...before.matchAll(/^\s*id\s*=\s*"([\w-]+)"/gm)].map((m) => ({ label: m[1] ?? "" })).slice(0, -1);
    if (options.length === 0) return null;
    const quoted = s.inText ? options : options.map((o) => (/^(true|false|\d+)$/.test(o.label) ? o : { ...o, apply: `"${o.label}"` }));
    return { from, options: quoted, validFor: /^[\w./:@-]*$/ };
  };
}

/**
 * The text of a workflow. Without `onChange` it can only be read. With `before`, it also shows what
 * changed since that text.
 */
export function Editor(p: { text: string; place: string; label: string; onChange?: (text: string) => void; onSave?: () => void; problems?: WorkflowProblem[]; before?: string }) {
  const box = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView>(null);
  const latest = useRef(p);
  latest.current = p;
  const help = useRef(new Compartment());
  const writes = Boolean(p.onChange);
  const schema = useRead("workflows.language", {}, writes).data?.schema as Schema | undefined;
  const values = useValues(p.place, writes);
  useEffect(() => {
    if (!box.current) return;
    const save = () => {
      latest.current.onSave?.();
      return true;
    };
    const made = new EditorView({
      parent: box.current,
      state: EditorState.create({
        doc: p.text,
        extensions: [
          look,
          EditorView.contentAttributes.of({ "aria-label": p.label, spellcheck: "false" }),
          writes
            ? [
                history(),
                closeBrackets(),
                highlightActiveLine(),
                highlightActiveLineGutter(),
                lintGutter(),
                help.current.of([]),
                // Tab moves on, as everywhere else, so that nobody is caught in here.
                keymap.of([{ key: "Mod-s", run: save }, ...closeBracketsKeymap, ...completionKeymap, ...historyKeymap, ...lintKeymap, ...defaultKeymap]),
                EditorView.updateListener.of((u) => u.docChanged && latest.current.onChange?.(u.state.doc.toString())),
              ]
            : [EditorState.readOnly.of(true), EditorView.editable.of(false), EditorView.contentAttributes.of({ tabindex: "0", role: "textbox", "aria-readonly": "true", "aria-multiline": "true" })],
          p.before === undefined ? [] : unifiedMergeView({ original: p.before, mergeControls: false, collapseUnchanged: { margin: 3, minSize: 6 } }),
        ],
      }),
    });
    view.current = made;
    return () => made.destroy();
  }, [writes, p.before, p.label]);
  // Changed by someone else, or by the canvas.
  useEffect(() => {
    const v = view.current;
    if (v && v.state.doc.toString() !== p.text) v.dispatch({ changes: { from: 0, to: v.state.doc.length, insert: p.text } });
  }, [p.text]);
  useEffect(() => {
    if (writes) view.current?.dispatch({ effects: help.current.reconfigure(autocompletion({ override: [suggest(schema, values)], icons: false })) });
  }, [schema, values, writes]);
  useEffect(() => {
    const v = view.current;
    if (!v || !writes) return;
    const text = v.state.doc.toString();
    const found = (p.problems ?? []).map((x) => {
      const line = v.state.doc.line(Math.min(v.state.doc.lines, Math.max(1, lineOf(text, x))));
      return { from: line.from, to: line.to, severity: "error" as const, message: fromServer(x.message) };
    });
    v.dispatch(setDiagnostics(v.state, found));
  }, [p.problems, writes]);
  return <div className="workflows-editor mono" ref={box} data-writes={writes} />;
}
