// The text of a document: written by several people at once, and shown as it reads (PLAN-11).
import { type Completion, type CompletionContext, type CompletionResult, autocompletion, completionKeymap } from "@codemirror/autocomplete";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { markdown, markdownKeymap, markdownLanguage } from "@codemirror/lang-markdown";
import { Annotation, type ChangeSpec, Compartment, EditorSelection, EditorState } from "@codemirror/state";
import { EditorView, drawSelection, keymap, placeholder } from "@codemirror/view";
import { Bold, Code, Heading, Italic, Link2, List, ListChecks, ListOrdered, MessageSquare, SquarePlus } from "lucide-react";
import { type ReactNode, useEffect, useRef, useState, useSyncExternalStore } from "react";
import { createPortal } from "react-dom";
import { callAll } from "../../api/client";
import type { Ops } from "../../api/ops.gen";
import { t } from "../../text";
import { Reference, RefusalText, Said, StatusMark, Who, WhoByName, mention, namedLike, references, useKinds } from "../../ui";
import { toServer } from "./copy";
import { headingsOf } from "./headings";
import { Holes, dropPen, look, marked, movePen, pens, setMarks } from "./look";
import { type Saving, Session } from "./session";

/** A part of the text, as the server counts it. */
export type Chosen = { version: number; from: number; to: number; quote: string };
const fromOthers = Annotation.define<boolean>();
/** How long it shows where someone else wrote last. */
const PEN = 20_000;

const mode = new Compartment();
const allowed = (writes: boolean) => [
  EditorView.editable.of(writes),
  EditorState.readOnly.of(!writes),
  placeholder(writes ? t("Write here. Several people can write at once. # begins a heading, - a list, @ names someone, and # with a word finds a ticket, pull request or document to link.") : t("Nothing is written here yet.")),
];

/** Offers people after an @, and tickets and other things by their words after a #. */
async function offer(c: CompletionContext): Promise<CompletionResult | null> {
  const typed = c.matchBefore(/(?:^|[\s(])[@#][\p{L}\p{N}_-]*$/u);
  if (!typed) return null;
  const at = typed.text.search(/[@#]/);
  const word = typed.text.slice(at + 1);
  const from = typed.from + at;
  // Titles need not contain what is typed as one piece, so it is asked again after every letter.
  if (typed.text[at] === "@") {
    const people = (await callAll("access.members", {})).filter((m) => m.active);
    const options: Completion[] = people
      .filter((m) => m.name.toLowerCase().includes(word.toLowerCase()))
      .slice(0, 8)
      .map((m) => ({ label: m.name, apply: `${mention(m, people)} `, ...(m.kind === "agent" ? { detail: t("Agent") } : {}) }));
    return { from, options, filter: false };
  }
  if (word.length < 2 || !/\p{L}/u.test(word)) return null;
  const found = await namedLike(word);
  return { from, options: found.map((f) => ({ label: f.title, detail: f.write, apply: `${f.write} ` })), filter: false };
}

/** Puts marks around the selection, or takes them away. */
function around(view: EditorView, mark: string): void {
  const { state } = view;
  view.dispatch(
    state.changeByRange((r) => {
      const n = mark.length;
      const inside = state.sliceDoc(r.from - n, r.from) === mark && state.sliceDoc(r.to, r.to + n) === mark;
      const changes: ChangeSpec[] = inside ? [{ from: r.from - n, to: r.from }, { from: r.to, to: r.to + n }] : [{ from: r.from, insert: mark }, { from: r.to, insert: mark }];
      const by = inside ? -n : n;
      return { changes, range: EditorSelection.range(r.anchor + by, r.head + by) };
    }),
    { userEvent: "input", scrollIntoView: true },
  );
  view.focus();
}
/** Begins each chosen line with this, or takes it away if all of them have it. */
function before(view: EditorView, mark: (n: number) => string, has: RegExp): void {
  const { state } = view;
  const { from, to } = state.selection.main;
  const lines = [];
  for (let at = from; at <= to; ) {
    const l = state.doc.lineAt(at);
    if (l.text.trim() || from === to) lines.push(l);
    at = l.to + 1;
  }
  const any = /^(\s*)(#{1,6} |[-*+] \[[ x]\] |[-*+] |\d+[.)] )?/;
  const all = lines.length > 0 && lines.every((l) => has.test(l.text));
  view.dispatch({
    changes: lines.map((l, n) => {
      const [whole = "", indent = ""] = any.exec(l.text) ?? [];
      return { from: l.from + indent.length, to: l.from + whole.length, insert: all ? "" : mark(n) };
    }),
    userEvent: "input",
    scrollIntoView: true,
  });
  view.focus();
}
function link(view: EditorView): void {
  const { from, to } = view.state.selection.main;
  const text = view.state.sliceDoc(from, to);
  const end = from + text.length + 3;
  view.dispatch({ changes: { from, to, insert: `[${text}](https://)` }, selection: text ? { anchor: end, head: end + 8 } : { anchor: from + 1 }, userEvent: "input" });
  view.focus();
}
const task = /^\s*[-*+] \[[ x]\] /;
const keys = keymap.of([
  { key: "Mod-b", run: (v) => (around(v, "**"), true) },
  { key: "Mod-i", run: (v) => (around(v, "*"), true) },
  { key: "Mod-e", run: (v) => (around(v, "`"), true) },
]);

function Tool(p: { name: string; keys?: string; disabled?: boolean; children: ReactNode; onPress: () => void }) {
  return (
    // The text keeps the focus and the selection when this is pressed with the mouse.
    <button type="button" className="icon-button" aria-label={p.name} title={p.keys ? t("{action} ({keys})", { action: p.name, keys: p.keys }) : p.name} disabled={p.disabled} onMouseDown={(e) => e.preventDefault()} onClick={p.onPress}>
      {p.children}
    </button>
  );
}
function State(p: { saving: Saving }) {
  const s = p.saving;
  if (s.state === "refused") return <StatusMark mark="failed" tone="bad">{t("Not saved")}</StatusMark>;
  if (s.state === "offline") return <StatusMark mark="warn" tone="wait">{t("Kept here until the connection is back")}</StatusMark>;
  if (s.state === "saving") return <StatusMark mark="half">{t("Saving now")}</StatusMark>;
  return <StatusMark mark="done" tone="good">{t("Saved")}</StatusMark>;
}

/** What brings the reader to a heading, by its number, and one that was chosen before the text was there. */
export type Jump = { go?: ((nth: number) => void) | undefined; wanted?: number | undefined };

export default function Editor(p: {
  detail: Ops["documents.get"]["output"];
  me: string | undefined;
  open: string | undefined;
  jump: { current: Jump };
  onOpen: (comment: string) => void;
  onComment: (chosen: Chosen) => void;
  onTicket: (chosen: Chosen) => void;
}) {
  const { document: doc, can_write: canWrite } = p.detail;
  const kinds = useKinds();
  const [saving, setSaving] = useState<Saving>({ state: "saved" });
  const [some, setSome] = useState(false);
  const [holes] = useState(() => new Holes());
  const drawn = useSyncExternalStore(holes.listen, holes.now);
  const host = useRef<HTMLDivElement>(null);
  const at = useRef<{ view: EditorView; session: Session }>(undefined);
  const latest = useRef(p);
  latest.current = p;
  const writes = canWrite && saving.state !== "refused";

  // The editor lives as long as the document is on screen. What changes later is told to it below.
  useEffect(() => {
    if (!host.current) return;
    const session = new Session(doc.id, doc.version, doc.text);
    const timers = new Map<string, ReturnType<typeof setTimeout>>();
    const view = new EditorView({
      parent: host.current,
      state: EditorState.create({
        doc: doc.text,
        extensions: [
          history(),
          drawSelection(),
          keys,
          autocompletion({ override: [offer], icons: false }),
          keymap.of([...completionKeymap, ...markdownKeymap, ...defaultKeymap, ...historyKeymap]),
          markdown({ base: markdownLanguage, addKeymap: false }),
          look({
            holes,
            references: (text) => {
              let from = 0;
              return references(text, kinds).flatMap((r) => {
                const start = from;
                from += r.length;
                if ("text" in r || "picture" in r) return [];
                if ("subject" in r) return [{ from: start, to: from, name: r.subject, show: () => <Reference subject={r.subject} /> }];
                if ("member" in r) return [{ from: start, to: from, name: `@member:${r.member}`, show: () => <Who id={r.member} /> }];
                return [{ from: start, to: from, name: `@${r.name}`, show: () => <WhoByName name={r.name} /> }];
              });
            },
            block: (text) => <Said text={text} />,
            tick: t("Done"),
          }),
          marked,
          pens(holes, (id) => <Who id={id} />),
          EditorView.lineWrapping,
          EditorView.perLineTextDirection.of(true),
          EditorView.contentAttributes.of({ "aria-label": t("Text of the document"), spellcheck: "true", tabindex: "0" }),
          mode.of(allowed(writes)),
          EditorView.updateListener.of((u) => {
            if (u.selectionSet || u.docChanged) setSome(!u.state.selection.main.empty);
            if (!u.docChanged) return;
            for (const tr of u.transactions) if (tr.docChanged && !tr.annotation(fromOthers)) session.type(tr.changes);
          }),
          EditorView.domEventHandlers({
            click: (e) => {
              const on = e.target instanceof Element ? e.target.closest<HTMLElement>("[data-comment]") : null;
              if (on?.dataset.comment) latest.current.onOpen(on.dataset.comment);
            },
          }),
        ],
      }),
    });
    session.onSaving = setSaving;
    session.onEdit = (changes, edit) => {
      const effects = [];
      if (edit.by.member !== latest.current.me) {
        let end = 0;
        changes.iterChanges((_a, _b, _c, to) => (end = to));
        effects.push(movePen.of({ by: edit.by.member, at: end }));
        clearTimeout(timers.get(edit.by.member));
        timers.set(edit.by.member, setTimeout(() => view.dispatch({ effects: dropPen.of(edit.by.member) }), PEN));
      }
      view.dispatch({ changes, effects, annotations: [fromOthers.of(true)] });
    };
    at.current = { view, session };
    const go = (nth: number) => {
      const h = headingsOf(view.state.doc.toString())[nth];
      if (!h) return;
      view.dispatch({ selection: { anchor: h.at }, effects: EditorView.scrollIntoView(h.at, { y: "start", yMargin: 64 }) });
      view.focus();
    };
    if (p.jump.current.wanted !== undefined) go(p.jump.current.wanted);
    p.jump.current = { go };
    const leaving = (e: BeforeUnloadEvent) => {
      if (session.copy.waits) e.preventDefault();
    };
    addEventListener("beforeunload", leaving);
    return () => {
      removeEventListener("beforeunload", leaving);
      for (const timer of timers.values()) clearTimeout(timer);
      session.onEdit = undefined;
      session.onSaving = undefined;
      view.destroy();
      at.current = undefined;
      p.jump.current = {};
    };
  }, [doc.id]);
  // What was typed and could not be saved stays on screen, to be copied.
  useEffect(() => at.current?.view.dispatch({ effects: mode.reconfigure(allowed(writes)) }), [writes]);

  useEffect(() => {
    const now = at.current;
    if (!now) return;
    now.session.heard(doc.version);
    // Places are counted in one version of the text, so they wait until this copy is there too.
    if (now.session.copy.version !== doc.version) return;
    const shown = new Set(p.detail.comments.filter((c) => !c.resolved).map((c) => c.id));
    const marks = doc.marks.filter((m) => shown.has(m.comment)).map((m) => ({ comment: m.comment, from: now.session.copy.place(m.from, 1), to: now.session.copy.place(m.to, -1) }));
    now.view.dispatch({ effects: setMarks.of({ marks, open: p.open }) });
  }, [p.detail, p.open, saving.state, writes]);

  const act = (what: (view: EditorView) => void) => () => at.current && what(at.current.view);
  /** Waits for what was just typed, because the server can only count in what it has. */
  const choose = (then: (chosen: Chosen) => void) => async () => {
    const now = at.current;
    if (!now) return;
    for (let n = 0; n < 40 && now.session.copy.waits; n++) await new Promise((r) => setTimeout(r, 100));
    const { from, to } = now.view.state.selection.main;
    if (now.session.copy.waits || from === to) return;
    const [a = 0, b = 0] = toServer(now.view.state.doc.toString(), [from, to]);
    then({ version: now.session.copy.version, from: a, to: b, quote: now.view.state.sliceDoc(from, to) });
  };
  return (
    <div className="paper">
      <div className="tools" role="toolbar" aria-label={t("Text")}>
        {writes && (
          <>
            <Tool name={t("Heading")} onPress={act((v) => before(v, () => "## ", /^#{1,6} /))}><Heading aria-hidden="true" /></Tool>
            <Tool name={t("Bold")} keys="Ctrl B" onPress={act((v) => around(v, "**"))}><Bold aria-hidden="true" /></Tool>
            <Tool name={t("Italic")} keys="Ctrl I" onPress={act((v) => around(v, "*"))}><Italic aria-hidden="true" /></Tool>
            <Tool name={t("Code")} keys="Ctrl E" onPress={act((v) => around(v, "`"))}><Code aria-hidden="true" /></Tool>
            <Tool name={t("Link")} onPress={act(link)}><Link2 aria-hidden="true" /></Tool>
            <Tool name={t("List")} onPress={act((v) => before(v, () => "- ", /^\s*[-*+] (?!\[)/))}><List aria-hidden="true" /></Tool>
            <Tool name={t("Numbered list")} onPress={act((v) => before(v, (n) => `${n + 1}. `, /^\s*\d+[.)] /))}><ListOrdered aria-hidden="true" /></Tool>
            <Tool name={t("Tasks")} onPress={act((v) => before(v, () => "- [ ] ", task))}><ListChecks aria-hidden="true" /></Tool>
          </>
        )}
        <span className="with-selection">
          <button type="button" className="button quiet" disabled={!some} title={some ? undefined : t("Select some text first")} onMouseDown={(e) => e.preventDefault()} onClick={() => void choose(p.onComment)()}>
            <MessageSquare aria-hidden="true" />
            {t("Comment")}
          </button>
          {writes && (
            <button type="button" className="button quiet" disabled={!some} title={some ? undefined : t("Select some text first")} onMouseDown={(e) => e.preventDefault()} onClick={() => void choose(p.onTicket)()}>
              <SquarePlus aria-hidden="true" />
              {t("Make a ticket")}
            </button>
          )}
        </span>
        {canWrite && (
          <span className="saving" role="status">
            <State saving={saving} />
          </span>
        )}
      </div>
      {saving.state === "refused" && (
        <div className="notice boxed" role="alert">
          <strong>{t("Your last words are only here")}</strong>
          <RefusalText error={saving.error} />
          <p>{t("Copy what you need, then load the page again.")}</p>
        </div>
      )}
      <div ref={host} />
      {drawn.map(([where, { key, inside }]) => createPortal(inside, where, key))}
    </div>
  );
}
