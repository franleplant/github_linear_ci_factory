// Where a word comes from (FAC-29). Agents coin names and rules and use them as if everybody knew them. Mark
// one in any text that someone wrote, and this says who wrote it first, whether a person ever did, and what
// it means, if somebody explained it. Whoever explains it does so once, for everyone who meets it.
import { type ReactNode, useEffect, useRef, useState, useSyncExternalStore } from "react";
import { Link } from "react-router";
import { CornerUpLeft, MessageCircleQuestion } from "lucide-react";
import { useAll, useRead } from "../api/client";
import type { Explained, WordUse } from "../api/ops.gen";
import { plural, rich, t } from "../text";
import { isFree } from "./arrival";
import { useCommand } from "./commands";
import { Dialog } from "./dialog";
import { FormButton, SelectField, TextField } from "./form";
import { prefs } from "./prefs";
import { Loaded } from "./states";
import { StatusMark } from "./status";
import { yoursFirst } from "./teams";
import { Reference } from "./things";
import { Time } from "./time";
import { By, Who, useMembers } from "./who";

/** A name has a few words. More of them are a sentence, and nobody else writes the same one. */
const MOST_WORDS = 5;
const MOST_LETTERS = 60;
export function nameIn(text: string): string | undefined {
  const name = text.trim().replaceAll(/^[^\p{L}\p{N}]+|[^\p{L}\p{N}]+$/gu, "");
  const fits = name.length > 1 && name.length <= MOST_LETTERS && !name.includes("\n") && /\p{L}/u.test(name) && name.split(/\s+/).length <= MOST_WORDS;
  return fits ? name : undefined;
}

/** The word someone asked about, from anywhere on the page. Empty while they still have to type it. */
let asked: string | undefined;
const listeners = new Set<() => void>();
export function askOrigin(words: string | undefined): void {
  asked = words;
  for (const l of listeners) l();
}
const subscribe = (l: () => void) => {
  listeners.add(l);
  return () => listeners.delete(l);
};

/** What words mean here that people explained, by the word in small letters. What only an agent explained is not marked in texts. */
export function useExplained(): Map<string, Explained> {
  const items = useRead("memory.words", {}).data?.items ?? [];
  const all = new Map<string, Explained>();
  for (const x of items) if (x.by_person && !all.has(x.word.toLowerCase())) all.set(x.word.toLowerCase(), x);
  return all;
}

/** A word in a text that somebody explained. It says so when it is pointed at, and the rest one click away. */
export function ExplainedWord(p: { word: string; children: ReactNode }) {
  const meaning = useExplained().get(p.word.toLowerCase())?.meaning;
  return (
    <button type="button" className="explained-word" dir="auto" title={meaning} aria-haspopup="dialog" onClick={() => askOrigin(p.word)}>
      {p.children}
    </button>
  );
}

function Use(p: { of: WordUse }) {
  const x = p.of;
  return (
    <div className="origin-use">
      <p className="small muted">
        {rich("{who} in {place}, {when}", { who: <Who key="who" id={x.by} />, place: <Reference key="place" subject={x.about} plain />, when: <Time key="when" at={x.at} /> })}
      </p>
      <blockquote dir="auto">{x.text.map((s, i) => (s.found ? <mark key={i}>{s.text}</mark> : <span key={i}>{s.text}</span>))}</blockquote>
      {x.changed && <p className="small muted">{t("This text may have been changed since, so the words can be newer than it is.")}</p>}
    </div>
  );
}

function Means(p: { word: string; begun: WordUse | null | undefined }) {
  const read = useRead("memory.words", { word: p.word });
  const teams = useAll("access.teams", {}, true).data?.items.filter((x) => x.access !== "read") ?? [];
  const items = read.data?.items;
  const known = items?.[0];
  const place = yoursFirst(teams).find((x) => x.scope === `team:${prefs().team}`) ?? yoursFirst(teams)[0];
  // Once it is explained, the button that had the focus is gone, and Escape would do nothing.
  const meaning = useRef<HTMLParagraphElement>(null);
  const missing = useRef(false);
  const has = known !== undefined;
  useEffect(() => {
    if (!items) return;
    if (!has) {
      missing.current = true;
      return;
    }
    if (!missing.current) return;
    missing.current = false;
    const later = setTimeout(() => isFree() && meaning.current?.focus(), 50);
    return () => clearTimeout(later);
  }, [items, has]);
  if (!items) return null;
  if (known)
    return (
      <div className="origin-means">
        <p dir="auto" ref={meaning} tabIndex={-1}>
          {known.meaning}
        </p>
        <p className="small muted">
          {rich("Explained by {who}, {when}", { who: <By key="who" of={known.by} />, when: <Time key="when" at={known.at} /> })}{" "}
        </p>
        {known.can_change && (
          <FormButton op="memory.correct" editing={`memory:${known.fact}`} label={t("Correct")} submit={t("Save")} input={(form) => ({ fact: known.fact, text: String(form.get("text")) })}>
            <TextField name="text" label={t("What it means")} rows={2} defaultValue={known.meaning} required autoFocus />
          </FormButton>
        )}
      </div>
    );
  return (
    <div className="origin-means">
      <p className="muted">{t("Nobody has said yet what it means.")}</p>
      {place && (
        <FormButton
          op="memory.save"
          label={t("Say what it means")}
          submit={t("Save")}
          about={`word:${p.word}`}
          input={(form) => ({ place: String(form.get("place") ?? place.scope), word: p.word, text: String(form.get("text")), ...(p.begun ? { source: p.begun.about } : {}) })}
        >
          <TextField name="text" label={t("What “{word}” means", { word: p.word })} hint={t("People see it wherever the word is used, and agents that start on work with it are told.")} rows={2} required autoFocus />
          {teams.length > 1 && <SelectField name="place" label={t("For")} options={yoursFirst(teams).map((x) => ({ value: x.scope, name: x.name }))} defaultValue={place.scope} />}
        </FormButton>
      )}
    </div>
  );
}

function Origin(p: { word: string; onLeave: () => void }) {
  const read = useRead("search.origin", { words: p.word });
  const isAgent = useMembers().get(read.data?.first?.by ?? "")?.kind === "agent";
  return (
    <div className="word-origin">
      <Loaded read={read}>
        {(x) => (
          <>
            <Means word={x.words} begun={x.first} />
            {!x.first ? (
              <p className="muted">{t("Nothing that you can read has these words. What was written less than a minute ago may still be missing, and code is not looked at.")}</p>
            ) : (
              <>
                <h3>{x.more ? t("Among the first to write it") : t("First written by")}</h3>
                <Use of={x.first} />
                {x.first_person ? (
                  x.first_person.about !== x.first.about || x.first_person.at !== x.first.at ? (
                    <>
                      <h3>{t("The first person to write it")}</h3>
                      <Use of={x.first_person} />
                    </>
                  ) : null
                ) : (
                  isAgent && <StatusMark mark="warn" tone="wait">{t("Only agents wrote it, and no person, as far as you can read.")}</StatusMark>
                )}
                <p className="small">
                  <Link to={`/search?q=${encodeURIComponent(`"${x.words}"`)}`} onClick={p.onLeave}>
                    {x.more ? t("Everything with these words") : plural(x.places, { one: "{n} place has these words", other: "{n} places have these words" })}
                  </Link>
                  <span className="muted">
                    {", "}
                    {[x.agents > 0 && plural(x.agents, { one: "by {n} agent", other: "by {n} agents" }), x.people > 0 && plural(x.people, { one: "by {n} person", other: "by {n} people" })].filter(Boolean).join(", ")}
                  </span>
                </p>
              </>
            )}
          </>
        )}
      </Loaded>
    </div>
  );
}

/** What someone marked in a text that somebody wrote, and where to offer to trace it. */
type Marked = { words: string; x: number; y: number };
function markedNow(): Marked | undefined {
  const s = document.getSelection();
  if (!s || s.isCollapsed || s.rangeCount === 0) return undefined;
  const words = nameIn(s.toString());
  // What people and agents wrote takes its direction from its own letters, and nothing else does.
  const inText = (n: Node | null) => (n instanceof Element ? n : n?.parentElement)?.closest('[dir="auto"]');
  const at = inText(s.anchorNode);
  if (!words || !at || !inText(s.focusNode) || at.closest("[contenteditable], .word-origin")) return undefined;
  const box = s.getRangeAt(0).getBoundingClientRect();
  return { words, x: box.left, y: box.bottom };
}

/** Offers it under what is marked, and shows it. Mounted once, by the shell. */
export function WhereFrom() {
  const words = useSyncExternalStore(subscribe, () => asked);
  const [marked, setMarked] = useState<Marked>();
  const down = useRef(false);
  useEffect(() => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    const later = () => {
      clearTimeout(timer);
      timer = setTimeout(() => !down.current && setMarked(markedNow()), 250);
    };
    const press = () => (down.current = true);
    const lift = () => {
      down.current = false;
      later();
    };
    const hide = () => setMarked(undefined);
    document.addEventListener("selectionchange", later);
    addEventListener("pointerdown", press);
    addEventListener("pointerup", lift);
    addEventListener("pointercancel", lift);
    addEventListener("scroll", hide, { capture: true, passive: true });
    return () => {
      clearTimeout(timer);
      document.removeEventListener("selectionchange", later);
      removeEventListener("pointerdown", press);
      removeEventListener("pointerup", lift);
      removeEventListener("pointercancel", lift);
      removeEventListener("scroll", hide, { capture: true });
    };
  }, []);
  const ask = (which: string) => {
    setMarked(undefined);
    askOrigin(which);
  };
  useCommand({
    id: "origin",
    name: t("Where a word comes from"),
    also: t("what does this mean jargon who said first explain glossary rule"),
    icon: <CornerUpLeft aria-hidden="true" />,
    named: (text) => (nameIn(text) ? t("Where “{text}” comes from", { text: nameIn(text) ?? text }) : undefined),
    run: (typed) => ask(nameIn(typed ?? "") ?? markedNow()?.words ?? ""),
  });
  const close = () => askOrigin(undefined);
  return (
    <>
      {marked && (
        <button
          type="button"
          className="button origin-offer"
          style={{ insetBlockStart: `min(${marked.y}px, calc(100vh - 8rem))`, left: `min(${marked.x}px, calc(100vw - 13rem))` }}
          // What is marked stays marked.
          onPointerDown={(e) => e.preventDefault()}
          onClick={() => ask(marked.words)}
        >
          <MessageCircleQuestion aria-hidden="true" />
          {t("Where is this from?")}
        </button>
      )}
      <Dialog open={words !== undefined} label={words ? t("“{word}”", { word: words }) : t("Where a word comes from")} onClose={close}>
        {words ? <Origin word={words} onLeave={close} /> : <Ask />}
      </Dialog>
    </>
  );
}
function Ask() {
  return (
    <form
      className="form"
      onSubmit={(e) => {
        e.preventDefault();
        askOrigin(nameIn(String(new FormData(e.currentTarget).get("words"))) ?? "");
      }}
    >
      <TextField name="words" label={t("A word or a short name")} hint={t("You can also mark it in any text.")} required autoFocus />
      <div className="end">
        <button type="submit" className="button primary">
          {t("Look")}
        </button>
      </div>
    </form>
  );
}
