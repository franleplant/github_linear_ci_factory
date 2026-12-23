// Shows Markdown the way it reads while it is written: headings are large, marks such as ** are out
// of the way until the cursor is there, and references are links with a title and a state.
import { syntaxTree } from "@codemirror/language";
import { type EditorState, type Extension, type Range, RangeSet, StateEffect, StateField } from "@codemirror/state";
import { Decoration, type DecorationSet, EditorView, ViewPlugin, type ViewUpdate, WidgetType } from "@codemirror/view";
import type { ReactNode } from "react";

/** Parts of the page that React draws inside the text. */
export class Holes {
  private all = new Map<HTMLElement, { key: string; inside: ReactNode }>();
  private last = 0;
  private listeners = new Set<() => void>();
  private shown: [HTMLElement, { key: string; inside: ReactNode }][] = [];
  private told = false;
  private changed(): void {
    this.shown = [...this.all];
    // The editor draws several at a time, and React must not be in the middle of drawing.
    if (this.told) return;
    this.told = true;
    queueMicrotask(() => {
      this.told = false;
      for (const l of this.listeners) l();
    });
  }
  fill(at: HTMLElement, inside: ReactNode): void {
    this.all.set(at, { key: String(++this.last), inside });
    this.changed();
  }
  empty(at: HTMLElement): void {
    if (this.all.delete(at)) this.changed();
  }
  listen = (l: () => void): (() => void) => {
    this.listeners.add(l);
    return () => this.listeners.delete(l);
  };
  now = () => this.shown;
}

class Hole extends WidgetType {
  readonly holes: Holes;
  /** Two with the same name look the same, so the first one stays. */
  readonly name: string;
  readonly inside: () => ReactNode;
  readonly block: boolean;
  constructor(holes: Holes, name: string, inside: () => ReactNode, block = false) {
    super();
    this.holes = holes;
    this.name = name;
    this.inside = inside;
    this.block = block;
  }
  override eq(other: Hole): boolean {
    return other.name === this.name;
  }
  override toDOM(): HTMLElement {
    const e = document.createElement(this.block ? "div" : "span");
    e.className = this.block ? "hole-block" : "hole";
    this.holes.fill(e, this.inside());
    return e;
  }
  override destroy(e: HTMLElement): void {
    this.holes.empty(e);
  }
  override ignoreEvent(): boolean {
    return !this.block;
  }
}
class Bullet extends WidgetType {
  override eq(): boolean {
    return true;
  }
  override toDOM(): HTMLElement {
    const e = document.createElement("span");
    e.className = "bullet";
    e.textContent = "•";
    return e;
  }
}
class Tick extends WidgetType {
  readonly done: boolean;
  readonly name: string;
  constructor(done: boolean, name: string) {
    super();
    this.done = done;
    this.name = name;
  }
  override eq(other: Tick): boolean {
    return other.done === this.done && other.name === this.name;
  }
  override toDOM(view: EditorView): HTMLElement {
    const e = document.createElement("input");
    e.type = "checkbox";
    e.checked = this.done;
    e.ariaLabel = this.name;
    e.disabled = view.state.readOnly;
    e.addEventListener("change", () => {
      const at = view.posAtDOM(e);
      view.dispatch({ changes: { from: at, to: at + 3, insert: this.done ? "[ ]" : "[x]" }, userEvent: "input" });
    });
    return e;
  }
  override ignoreEvent(): boolean {
    return true;
  }
}

export type Drawn = {
  holes: Holes;
  /** The references in a line of text. */
  references: (text: string) => { from: number; to: number; name: string; show: () => ReactNode }[];
  /** A table or an image, shown as it reads. */
  block: (markdown: string) => ReactNode;
  tick: string;
};

const heading = /^(?:ATX|Setext)Heading(\d)$/;
const hidden = Decoration.replace({});
/** Each line reads in the direction of its own language. */
const written = Decoration.line({ attributes: { dir: "auto" } });
const inline: Record<string, string> = { Emphasis: "em", StrongEmphasis: "strong", InlineCode: "code", Strikethrough: "struck", Link: "link" };

/** Whether the cursor or the selection is here, so that what is written is shown as it is. */
const touched = (state: EditorState, from: number, to: number): boolean => !state.readOnly && state.selection.ranges.some((r) => r.from <= to && r.to >= from);

function draw(view: EditorView, d: Drawn): DecorationSet {
  const { state } = view;
  const all: Range<Decoration>[] = [];
  const plain: { from: number; to: number }[] = [];
  const line = (from: number, to: number, name: string) => {
    for (let at = from; at <= to; ) {
      const l = state.doc.lineAt(at);
      all.push(Decoration.line({ class: name }).range(l.from));
      at = l.to + 1;
    }
  };
  for (const { from, to } of view.visibleRanges) {
    syntaxTree(state).iterate({
      from,
      to,
      enter: (n) => {
        const level = heading.exec(n.name)?.[1];
        const here = touched(state, n.from, n.to);
        const hide = (a: number, b: number) => {
          if (b > a) all.push(hidden.range(a, b));
        };
        if (level) {
          line(n.from, n.to, `h h${level}`);
          const mark = n.node.getChild("HeaderMark");
          if (mark && level && n.name.startsWith("ATX") && !here) hide(mark.from, Math.min(mark.to + 1, n.to));
        } else if (n.name in inline) {
          all.push(Decoration.mark({ class: `as-${inline[n.name]}` }).range(n.from, n.to));
          if (n.name === "InlineCode" || n.name === "Link") plain.push({ from: n.from, to: n.to });
          if (here) return;
          if (n.name === "Link") {
            const marks = n.node.getChildren("LinkMark");
            const [open, close] = marks;
            if (open && close && n.node.getChild("URL")) {
              hide(open.from, open.to);
              hide(close.from, n.to);
            }
            return;
          }
          for (const kind of ["EmphasisMark", "CodeMark", "StrikethroughMark"]) for (const m of n.node.getChildren(kind)) hide(m.from, m.to);
        } else if (n.name === "FencedCode" || n.name === "CodeBlock") {
          plain.push({ from: n.from, to: n.to });
          line(n.from, n.to, "fenced");
        } else if (n.name === "URL" || n.name === "Autolink") {
          plain.push({ from: n.from, to: n.to });
        } else if (n.name === "Blockquote") {
          line(n.from, n.to, "quoted");
        } else if (n.name === "QuoteMark") {
          if (!touched(state, state.doc.lineAt(n.from).from, state.doc.lineAt(n.from).to)) hide(n.from, Math.min(n.to + 1, state.doc.lineAt(n.from).to));
        } else if (n.name === "HorizontalRule") {
          if (!here) line(n.from, n.from, "rule");
        } else if (n.name === "ListItem") {
          line(n.from, n.from, "item");
        } else if (n.name === "ListMark") {
          const bullet = n.node.parent?.parent?.name === "BulletList";
          const task = n.node.parent?.getChild("Task");
          if (task && !touched(state, n.from, n.to)) hide(n.from, Math.min(n.to + 1, task.from));
          else if (bullet && !touched(state, n.from, n.to)) all.push(Decoration.replace({ widget: new Bullet() }).range(n.from, n.to));
        } else if (n.name === "TaskMarker") {
          const done = state.sliceDoc(n.from, n.to) !== "[ ]";
          if (done) line(n.from, n.from, "ticked");
          all.push(Decoration.replace({ widget: new Tick(done, d.tick) }).range(n.from, n.to));
        }
      },
    });
    for (let at = from; at <= to; ) {
      const l = state.doc.lineAt(at);
      all.push(written.range(l.from));
      for (const r of d.references(l.text)) {
        const [a, b] = [l.from + r.from, l.from + r.to];
        // Only while it is being typed. A selection over it leaves it as it is.
        const typing = !state.readOnly && state.selection.ranges.some((s) => s.empty && s.from > a && s.from <= b);
        if (typing || plain.some((p) => p.from < b && p.to > a)) continue;
        all.push(Decoration.replace({ widget: new Hole(d.holes, r.name, r.show) }).range(a, b));
      }
      at = l.to + 1;
    }
  }
  return Decoration.set(all, true);
}

/** Tables and images take lines of their own, which only the state can give them. */
function drawBlocks(state: EditorState, d: Drawn): DecorationSet {
  const all: Range<Decoration>[] = [];
  syntaxTree(state).iterate({
    enter: (n) => {
      if (n.name !== "Table" && n.name !== "Image") return;
      const [first, last] = [state.doc.lineAt(n.from), state.doc.lineAt(n.to)];
      const alone = first.from === n.from && last.to === n.to;
      if (!alone || touched(state, first.from, last.to)) return;
      const text = state.sliceDoc(n.from, n.to);
      all.push(Decoration.replace({ widget: new Hole(d.holes, text, () => d.block(text), true), block: true }).range(n.from, n.to));
    },
  });
  return Decoration.set(all, true);
}

export function look(d: Drawn): Extension {
  const blocks = StateField.define<DecorationSet>({
    create: (state) => drawBlocks(state, d),
    update: (was, tr) => (tr.docChanged || tr.selection || syntaxTree(tr.state) !== syntaxTree(tr.startState) ? drawBlocks(tr.state, d) : was),
    provide: (f) => EditorView.decorations.from(f),
  });
  const lines = ViewPlugin.fromClass(
    class {
      all: DecorationSet;
      constructor(view: EditorView) {
        this.all = draw(view, d);
      }
      update(u: ViewUpdate) {
        if (u.docChanged || u.viewportChanged || u.selectionSet || syntaxTree(u.state) !== syntaxTree(u.startState)) this.all = draw(u.view, d);
      }
    },
    { decorations: (p) => p.all },
  );
  return [blocks, lines];
}

/** Words that someone commented on. */
export type Mark = { comment: string; from: number; to: number };
export const setMarks = StateEffect.define<{ marks: Mark[]; open: string | undefined }>();
export const marked = StateField.define<{ marks: Mark[]; open: string | undefined }>({
  create: () => ({ marks: [], open: undefined }),
  update: (was, tr) => {
    let now = was;
    if (tr.docChanged) now = { ...now, marks: now.marks.map((m) => ({ ...m, from: tr.changes.mapPos(m.from, 1), to: tr.changes.mapPos(m.to, -1) })) };
    for (const e of tr.effects) if (e.is(setMarks)) now = e.value;
    return now;
  },
  provide: (f) =>
    EditorView.decorations.from(f, ({ marks, open }) =>
      Decoration.set(
        marks.filter((m) => m.to > m.from).map((m) => Decoration.mark({ class: "commented", attributes: { "data-comment": m.comment, "data-open": String(m.comment === open) } }).range(m.from, m.to)),
        true,
      ),
    ),
});

/** Where someone else wrote last. */
export type Pen = { by: string; at: number };
export const movePen = StateEffect.define<Pen>();
export const dropPen = StateEffect.define<string>();
class Caret extends WidgetType {
  readonly by: string;
  readonly hole: Hole;
  constructor(holes: Holes, by: string, name: ReactNode) {
    super();
    this.by = by;
    this.hole = new Hole(holes, by, () => name);
  }
  override eq(other: Caret): boolean {
    return other.by === this.by;
  }
  override toDOM(): HTMLElement {
    const e = this.hole.toDOM();
    e.className = "caret";
    return e;
  }
  override destroy(e: HTMLElement): void {
    this.hole.destroy(e);
  }
}
export function pens(holes: Holes, name: (id: string) => ReactNode): Extension {
  return StateField.define<RangeSet<Decoration>>({
    create: () => Decoration.none,
    update: (was, tr) => {
      let now = was.map(tr.changes);
      for (const e of tr.effects) {
        const by = e.is(movePen) ? e.value.by : e.is(dropPen) ? e.value : undefined;
        if (by === undefined) continue;
        now = now.update({ filter: (_a, _b, d) => (d.spec.widget as Caret).by !== by });
        if (e.is(movePen)) now = now.update({ add: [Decoration.widget({ widget: new Caret(holes, by, name(by)), side: 1 }).range(e.value.at)] });
      }
      return now;
    },
    provide: (f) => EditorView.decorations.from(f),
  });
}
