// A place to edit code. It is loaded only where someone edits.
import { closeBrackets, closeBracketsKeymap } from "@codemirror/autocomplete";
import { defaultKeymap, history, historyKeymap, indentLess, indentMore } from "@codemirror/commands";
import { HighlightStyle, LanguageDescription, bracketMatching, indentOnInput, indentUnit, syntaxHighlighting } from "@codemirror/language";
import { languages } from "@codemirror/language-data";
import { highlightSelectionMatches, search, searchKeymap } from "@codemirror/search";
import { Compartment, EditorState } from "@codemirror/state";
import { EditorView, drawSelection, highlightActiveLine, keymap, lineNumbers } from "@codemirror/view";
import { tags } from "@lezer/highlight";
import { useEffect, useRef } from "react";
import { t } from "../text";

const colors = HighlightStyle.define([
  { tag: [tags.keyword, tags.operatorKeyword, tags.modifier, tags.self], color: "var(--code-token-keyword)" },
  { tag: [tags.string, tags.special(tags.string), tags.regexp], color: "var(--code-token-string)" },
  { tag: [tags.number, tags.bool, tags.null, tags.atom, tags.constant(tags.name)], color: "var(--code-token-constant)" },
  { tag: [tags.function(tags.variableName), tags.function(tags.propertyName), tags.typeName, tags.className, tags.macroName, tags.tagName], color: "var(--code-token-function)" },
  { tag: [tags.comment, tags.punctuation], color: "var(--code-token-comment)" },
  { tag: [tags.link, tags.url], color: "var(--code-token-link)" },
  { tag: tags.heading, fontWeight: "650" },
  { tag: tags.strong, fontWeight: "650" },
  { tag: tags.emphasis, fontStyle: "italic" },
]);

/** What the file itself indents with. */
function unit(text: string): string {
  const first = /^([ \t]+)\S/m.exec(text)?.[1] ?? "  ";
  return first.startsWith("\t") ? "\t" : first.length >= 8 ? "    " : first.length % 2 ? "  " : first;
}

const named = (label: string) => EditorView.contentAttributes.of({ "aria-label": label, "aria-describedby": "editor-hint", spellcheck: "false", tabindex: "0" });

/**
 * Edits a text. The text given at first is where it starts, and `onChange` says each change.
 * Tab indents once someone is typing. Before that, and after Escape, it moves on as everywhere.
 */
export function CodeEditor(p: { text: string; path: string; label: string; onChange: (text: string) => void }) {
  const at = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView>(undefined);
  const language = useRef(new Compartment());
  const about = useRef(new Compartment());
  const change = useRef(p.onChange);
  change.current = p.onChange;

  useEffect(() => {
    if (!at.current) return;
    let typing = false;
    const tab = (run: typeof indentMore) => (v: EditorView) => typing && run(v);
    const v = new EditorView({
      parent: at.current,
      state: EditorState.create({
        doc: p.text,
        extensions: [
          lineNumbers(),
          history(),
          drawSelection(),
          indentOnInput(),
          bracketMatching(),
          closeBrackets(),
          highlightActiveLine(),
          highlightSelectionMatches(),
          search({ top: true }),
          indentUnit.of(unit(p.text)),
          EditorState.tabSize.of(4),
          syntaxHighlighting(colors),
          language.current.of([]),
          about.current.of(named(p.label)),
          EditorView.domEventHandlers({
            focus: () => void (typing = false),
            mousedown: () => void (typing = true),
            keydown: (e) => {
              if (e.key === "Escape") typing = false;
            },
          }),
          EditorView.updateListener.of((u) => {
            if (!u.docChanged) return;
            typing = true;
            change.current(u.state.doc.toString());
          }),
          keymap.of([{ key: "Tab", run: tab(indentMore), shift: tab(indentLess) }, ...closeBracketsKeymap, ...searchKeymap, ...historyKeymap, ...defaultKeymap]),
        ],
      }),
    });
    view.current = v;
    return () => v.destroy();
  }, []);

  useEffect(() => view.current?.dispatch({ effects: about.current.reconfigure(named(p.label)) }), [p.label]);
  useEffect(() => {
    let stopped = false;
    const kind = LanguageDescription.matchFilename(languages, p.path.split("/").pop() ?? "");
    void kind?.load().then((l) => {
      if (!stopped) view.current?.dispatch({ effects: language.current.reconfigure(l) });
    }, () => undefined);
    return () => {
      stopped = true;
    };
  }, [p.path]);

  return (
    <div className="editor">
      {/* What is in a file is nobody's to translate. */}
      <div ref={at} dir="ltr" className="mono" />
      <p className="hint" id="editor-hint">
        {t("Tab indents while you type. Press Escape, then Tab, to leave the text.")}
      </p>
    </div>
  );
}
