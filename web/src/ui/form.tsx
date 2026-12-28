import { ChevronDown, TriangleAlert } from "lucide-react";
import { type FormEvent, type ReactNode, type RefObject, useContext, useEffect, useId, useRef, useState } from "react";
import { ComboBox, ComboBoxStateContext, Input, Button as Press, ListBox, ListBoxItem, Popover } from "react-aria-components";
import { flushSync } from "react-dom";
import { useLocation } from "react-router";
import { type Asking, type Now, Refused, type Shown, org, titleOf, unchanged, useAct, useCurrent, useRead } from "../api/client";
import { type OpName, type Ops, ops } from "../api/ops.gen";
import { t } from "../text";
import { Keys, useCommand } from "./commands";
import { Dialog } from "./dialog";
import { type Control, type Field, baseOf, controlsOf, fill, isWorthKeeping, keep, readKept, setValue, valueOf } from "./kept";
import { NamingArea } from "./naming";
import { usePrefs } from "./prefs";
import { RefusalText } from "./states";
import { Tip } from "./tip";
import { toast } from "./toast";
import { verbOf, verbs } from "./verbs";

type FieldProps = {
  name: string;
  /** What someone else wrote goes in `bdi`. */
  label: ReactNode;
  /** What it is for, or the form it takes. It waits behind a mark beside the label. */
  hint?: ReactNode;
  /** Written out under the label: what follows from it, who reads it, or that it is shown only once. */
  tell?: ReactNode;
  required?: boolean;
  autoFocus?: boolean;
};

/** The names of what describes a field, for the field itself. */
const describes = (p: { hint?: ReactNode; tell?: ReactNode }, id: string): string | undefined => [p.tell && `${id}-tell`, p.hint && `${id}-hint`].filter(Boolean).join(" ") || undefined;
/** The mark beside a label, with what it is for. */
export function Hint(p: { of: ReactNode; id?: string; children: ReactNode }) {
  return p.children ? (
    <Tip about={typeof p.of === "string" ? p.of : t("this field")} {...(p.id ? { id: p.id } : {})}>
      {p.children}
    </Tip>
  ) : null;
}

function Labelled(p: { label: ReactNode; hint?: ReactNode; tell?: ReactNode; id: string; required?: boolean | undefined; search?: boolean; children: ReactNode }) {
  return (
    <div className="field">
      <span className="labelled">
        <label htmlFor={p.id}>
          {p.label} {!p.required && !p.search && <span className="muted">{t("optional")}</span>}
        </label>
        <Hint of={p.label} id={`${p.id}-hint`}>
          {p.hint}
        </Hint>
      </span>
      {p.tell && (
        <p className="hint" id={`${p.id}-tell`}>
          {p.tell}
        </p>
      )}
      {p.children}
    </div>
  );
}

/** With a last day, browsers take four digits for a year instead of six. */
const LAST_DAY = "9999-12-31";

/** One line of text, or several with `rows`. `known` is offered while typing, and anything else can be typed. */
export function TextField(
  p: FieldProps & { defaultValue?: string; rows?: number; maxLength?: number; type?: "text" | "search" | "password" | "email" | "url" | "number" | "date" | "datetime-local"; autoComplete?: string; mono?: boolean; known?: string[]; pattern?: string; fractions?: boolean; min?: number; max?: number; placeholder?: string; onChange?: (value: string) => void },
) {
  const id = useId();
  const shared = {
    onChange: (e: { target: { value: string } }) => p.onChange?.(e.target.value),
    id,
    name: p.name,
    required: p.required,
    autoFocus: p.autoFocus,
    defaultValue: p.defaultValue,
    maxLength: p.maxLength,
    placeholder: p.placeholder,
    autoComplete: p.autoComplete ?? "off",
    dir: "auto",
    className: p.mono ? "mono" : undefined,
    "data-now": p.defaultValue ?? "",
    "aria-describedby": describes(p, id),
  };
  return (
    <Labelled label={p.label} hint={p.hint} tell={p.tell} id={id} required={p.required} search={p.type === "search"}>
      {p.rows ? p.mono ? <textarea {...shared} rows={p.rows} /> : <NamingArea {...shared} rows={p.rows} /> : <input {...shared} list={p.known?.length ? `${id}-known` : undefined} type={p.type ?? "text"} pattern={p.pattern} min={p.min} max={p.type === "date" ? LAST_DAY : p.max} step={p.fractions ? "any" : undefined} />}
      {Boolean(p.known?.length) && (
        <datalist id={`${id}-known`}>
          {p.known?.map((x) => (
            <option key={x} value={x} />
          ))}
        </datalist>
      )}
    </Labelled>
  );
}

export type Option = { value: string; name: string; note?: string; /** Other words that it is found by, where nothing is sent with a form. */ also?: string };

/** One of a few. For many, or ones that need finding, use `Picker`. */
/** With `choose`, nothing is chosen at first, for what nobody should decide by leaving it as it is. */
export function SelectField(p: FieldProps & { options: Option[]; defaultValue?: string; choose?: boolean; onChange?: (value: string) => void }) {
  const id = useId();
  return (
    <Labelled label={p.label} hint={p.hint} tell={p.tell} id={id} required>
      <select id={id} name={p.name} onChange={(e) => p.onChange?.(e.target.value)} defaultValue={p.choose ? "" : p.defaultValue} data-now={p.choose ? "" : (p.defaultValue ?? p.options[0]?.value)} required={p.choose || p.required} aria-describedby={describes(p, id)}>
        {p.choose && (
          <option value="" disabled>
            {t("Choose")}
          </option>
        )}
        {p.options.map((o) => (
          <option key={o.value} value={o.value}>
            {o.name}
          </option>
        ))}
      </select>
    </Labelled>
  );
}

export function CheckField(p: { name: string; label: ReactNode; hint?: ReactNode; tell?: ReactNode; defaultChecked?: boolean; onChange?: (checked: boolean) => void }) {
  const id = useId();
  return (
    <div className="check">
      <input type="checkbox" data-now={String(p.defaultChecked ?? false)} id={id} name={p.name} onChange={(e) => p.onChange?.(e.target.checked)} defaultChecked={p.defaultChecked} aria-describedby={describes(p, id)} />
      <span className="labelled">
        <label htmlFor={id}>{p.label}</label>
        <Hint of={p.label} id={`${id}-hint`}>
          {p.hint}
        </Hint>
      </span>
      {p.tell && (
        <p className="hint" id={`${id}-tell`}>
          {p.tell}
        </p>
      )}
    </div>
  );
}

/**
 * The first that fits what was typed is marked, so that Enter or Tab takes it. Otherwise a whole name could
 * stand there while nobody was chosen. Names can still arrive after that, also the very one that was typed, so
 * what was marked here is looked for again. What someone went to with the arrows stays.
 */
function First() {
  const state = useContext(ComboBoxStateContext);
  const { inputValue = "", isOpen = false, selectedItem } = state ?? {};
  const at = state?.selectionManager.focusedKey ?? null;
  const ours = useRef<typeof at>(null);
  useEffect(() => {
    if (!state || !isOpen || (at !== null && at !== ours.current) || inputValue === "" || inputValue === selectedItem?.textValue) return;
    const mark = () => {
      const all = [...state.collection].filter((o) => o.type === "item");
      const typed = inputValue.trim().toLowerCase();
      const best = all.find((o) => o.textValue.toLowerCase() === typed) ?? all[0];
      if (!best) return;
      ours.current = best.key;
      state.selectionManager.setFocusedKey(best.key);
    };
    // After the list has let go of the one before, which it does whenever something is typed.
    const timer = setTimeout(mark);
    // Whoever types fast presses Enter before that. It is marked before the key arrives at the field.
    const key = (e: KeyboardEvent) => (e.key === "Enter" || e.key === "Tab") && flushSync(mark);
    addEventListener("keydown", key, true);
    return () => {
      clearTimeout(timer);
      removeEventListener("keydown", key, true);
    };
  }, [inputValue, isOpen, at, state?.collection]);
  return null;
}

/** The field of a picker. A click in it shows what there is, because not everyone knows what to type. */
function Typed(p: { autoFocus: boolean; placeholder: string }) {
  const state = useContext(ComboBoxStateContext);
  return <Input {...p} dir="auto" onClick={() => !state?.isOpen && state?.open(null, "manual")} />;
}

/** Finds one of many by typing. Use `name` in a form, or only `onPick` to act at once. */
export function Picker(p: { label: string; options: Option[]; name?: string; onPick?: (value: string) => void; placeholder?: string; busy?: boolean; waiting?: boolean; required?: boolean }) {
  // A new, empty one after each pick, with the focus still in it.
  const [round, setRound] = useState(0);
  // A list closes when the page scrolls. The browser also scrolls to a field that gets the focus,
  // and on a slow machine that arrives after a key opened the list. That scroll closes nothing.
  const opened = useRef(0);
  useEffect(() => {
    const scrolled = (e: Event) => {
      if (performance.now() - opened.current < 400) e.stopImmediatePropagation();
    };
    addEventListener("scroll", scrolled, true);
    return () => removeEventListener("scroll", scrolled, true);
  }, []);
  return (
    <ComboBox
      key={round}
      onOpenChange={(open) => {
        if (open) opened.current = performance.now();
      }}
      className="field picker"
      aria-label={p.label}
      allowsEmptyCollection
      isDisabled={p.busy ?? false}
      isRequired={p.required ?? false}
      {...(p.name ? { name: p.name } : {})}
      defaultItems={p.options.map((o) => ({ ...o, id: o.value }))}
      onSelectionChange={(key) => {
        if (key === null || !p.onPick) return;
        p.onPick(String(key));
        // In a form the choice stays, because it is still to be sent.
        if (!p.name) setRound(round + 1);
      }}
    >
      <First />
      <span className="label" aria-hidden="true">
        {p.label} {p.name && !p.required && <span className="muted">{t("optional")}</span>}
      </span>
      <div className="with-button">
        <Typed autoFocus={round > 0} placeholder={p.placeholder ?? t("Type to find")} />
        <Press className="icon-button" aria-label={t("Show all")}>
          <ChevronDown aria-hidden="true" />
        </Press>
      </div>
      <Popover className="popover">
        <ListBox<Option & { id: string }> className="options" renderEmptyState={() => <p className="nothing">{p.waiting ? t("Loading") : t("Nothing matches.")}</p>}>
          {(o) => (
            <ListBoxItem className="option" textValue={o.also && !p.name ? `${o.name} ${o.also}` : o.name}>
              <span dir="auto">{o.name}</span>
              {o.note && <span className="muted small">{o.note}</span>}
            </ListBoxItem>
          )}
        </ListBox>
      </Popover>
    </ComboBox>
  );
}

type FormProps<O extends OpName> = {
  op: O;
  /** Turns what was typed into the operation's input. */
  input: (form: FormData) => Ops[O]["input"];
  /** The object being edited, such as `team:core`, so that nobody's change to it is lost (QUAL-10). */
  editing?: string | { subject: string; version?: number } | undefined;
  submit?: string;
  onDone?: (output: Ops[O]["output"]) => void;
  onCancel?: () => void;
  /** For what cannot simply be undone: what remains possible, if anything does. */
  lasting?: string;
  /** What the button for `onCancel` says, where leaving is an answer of its own. */
  cancel?: string;
  /** Shows what it does before the server has answered, where the form is one that can be put back. */
  now?: Now<O> | undefined;
  /** What it is about, if that is the same wherever it is opened. Otherwise what was typed is there again only on the same page. */
  about?: string;
  children: ReactNode;
};
/** What was typed in a form that was put away while it is saved, and why it is back. */
type Typed = { fields: Field[]; error: Refused };
type Away = { onAway?: () => void; onBack?: (typed: Typed) => void; typed?: Typed | undefined; /** What someone already wrote elsewhere. It goes into the first field for text. */ words?: string | undefined };

const nameOf = (c: Control): string => c.labels?.[0]?.firstChild?.textContent?.trim() || (c.getAttribute("aria-label") ?? c.name);
type Clash = { control: Control; label: string; theirs: string };

/**
 * Brings what someone else changed into a form that is open. `data-now` on a field is its saved
 * value, and `data-base` the saved value that what is typed there started from. A field that
 * only one of the two changed needs no question. The rest are returned.
 */
function bringIn(form: HTMLFormElement): Clash[] {
  const clashes: Clash[] = [];
  for (const control of form.querySelectorAll<Control>("[data-now]")) {
    const theirs = control.dataset.now ?? "";
    const base = control.dataset.base ?? theirs;
    const mine = valueOf(control);
    if (mine === base) setValue(control, theirs);
    else if (theirs !== base && theirs !== mine) {
      const shown = control instanceof HTMLSelectElement ? ([...control.options].find((o) => o.value === theirs)?.text ?? theirs) : theirs;
      clashes.push({ control, label: nameOf(control), theirs: shown });
      continue;
    }
    control.dataset.base = theirs;
  }
  return clashes;
}

const same = (a: Clash[], b: Clash[]): boolean => a.length === b.length && a.every((x, i) => x.control === b[i]?.control && x.theirs === b[i]?.theirs);
/** Answers that leave open whether it was done. */
const UNKNOWN = ["offline", "unavailable", "broken"];
/** Long enough for what was read to be on the screen. */
const drawn = () => new Promise((r) => setTimeout(r, 20));
/**
 * Holds on to what someone types. A field that is drawn anew, such as after choosing another team, gets it
 * back, and so does the form when it is opened again after it was closed or the page was loaded again.
 */
function useTyped(form: RefObject<HTMLFormElement | null>, about: () => string) {
  const me = useRead("access.me", {}, org() !== "").data?.id;
  const typed = useRef(new Map<string, Field>());
  const filled = useRef(new WeakSet<Control>());
  const at = useRef<string>(undefined);
  // What is filled in here is not typed, and the fields after it still wait for their turn.
  const filling = useRef(false);
  const [back, setBack] = useState(false);
  /** Several can have one name, so each is known by its place among them too. */
  const named = (): [string, Control][] => {
    const count = new Map<string, number>();
    return (form.current ? controlsOf(form.current) : []).map((c) => {
      const n = count.get(c.name) ?? 0;
      count.set(c.name, n + 1);
      return [`${c.name} ${n}`, c];
    });
  };
  const store = (fields: Field[]) => {
    if (me && at.current && form.current && isWorthKeeping(form.current)) keep(me, at.current, fields);
  };
  useEffect(() => {
    if (!me || at.current !== undefined || !form.current) return;
    at.current = about();
    const before = isWorthKeeping(form.current) ? (readKept(me, at.current) as Field[]) : [];
    for (const f of before) if (!typed.current.has(f.name)) typed.current.set(f.name, f);
    if (before.length > 0) setBack(true);
  }, [me]);
  // After any drawing, because fields come and go.
  useEffect(() => {
    if (typed.current.size === 0) return;
    for (const [name, c] of named()) {
      if (filled.current.has(c)) continue;
      const was = typed.current.get(name);
      // The choice may not have arrived yet.
      if (was && c instanceof HTMLSelectElement && ![...c.options].some((o) => o.value === was.value)) continue;
      filled.current.add(c);
      if (!was) continue;
      c.dataset.base = was.base;
      filling.current = true;
      fill(c, was.value);
      filling.current = false;
    }
  });
  return {
    back,
    heard: () => {
      if (filling.current) return;
      for (const [name, c] of named()) {
        if (c.type === "password") continue;
        filled.current.add(c);
        if (valueOf(c) === baseOf(c)) typed.current.delete(name);
        else typed.current.set(name, { name, value: valueOf(c), base: baseOf(c) });
      }
      store([...typed.current.values()]);
    },
    /** It was sent. */
    sent: () => {
      if (me && at.current) keep(me, at.current, []);
    },
    startOver: () => {
      typed.current.clear();
      store([]);
      setBack(false);
      for (const [, c] of named()) {
        delete c.dataset.base;
        fill(c, c.dataset.now ?? "");
      }
      // The button that was pressed is gone, and the focus would go with it.
      const all = named().map(([, c]) => c);
      (all.find((c) => !(c instanceof HTMLSelectElement)) ?? all[0])?.focus();
    },
  };
}

/** Why there is something in what was just opened, and the way to be rid of it. */
export const HereAgain = (p: { onStartOver: () => void }) => (
  <p className="muted" role="status">
    {t("What you typed before is here again.")}{" "}
    <button type="button" className="link" onClick={p.onStartOver}>
      {t("Start over")}
    </button>
  </p>
);

/**
 * Like `useState`, for an editor with a state of its own: what differs from the start is there again
 * after the page was left or loaded again. Call `sent` once it is saved. Where the start moves on,
 * `isChanged` says whether there is anything to keep.
 */
export function useKept<T>(what: string, start: T, isChanged?: (now: T) => boolean) {
  const me = useRead("access.me", {}, org() !== "").data?.id ?? "";
  const [first] = useState(start);
  const [before] = useState(() => (me ? (readKept(me, what)[0] as T | undefined) : undefined));
  const [value, setValue] = useState(before ?? first);
  const [back, setBack] = useState(before !== undefined);
  const over = useRef(false);
  const changed = isChanged ? isChanged(value) : JSON.stringify(value) !== JSON.stringify(first);
  useEffect(() => {
    if (me && !over.current) keep(me, what, changed ? [value] : []);
  }, [me, what, value, changed]);
  return {
    value,
    setValue,
    back,
    startOver: () => {
      setValue(first);
      setBack(false);
    },
    sent: () => {
      over.current = true;
      if (me) keep(me, what, []);
    },
  };
}

/** Whether all it edits is in fields that take in what others change. A `Picker` is not, and neither is state of its own. */
const whole = (form: HTMLFormElement): boolean => !form.querySelector("[data-own-state], input[name]:not([data-now])");

/**
 * A form for one operation. What was typed stays until it is saved. If someone else changes the
 * object meanwhile, their changes to other fields appear here, and where both changed the same
 * field the person chooses, so nobody's change disappears silently (QUAL-10).
 */
export function Form<O extends OpName>(p: FormProps<O> & Away) {
  const [clashes, setClashes] = useState<Clash[]>([]);
  const [overtaken, setOvertaken] = useState(false);
  // Each try is a message of its own, so that a screen reader says it again.
  const [missing, setMissing] = useState({ text: "", tries: 0 });
  const form = useRef<HTMLFormElement>(null);
  const saving = useRef(false);
  // Counts the times it was asked to save. One that led to a question ends there.
  const turn = useRef(0);
  const current = useCurrent(p.op);
  // What cannot take in changes by itself is saved only over what it showed when it opened.
  const opened = useRef<number | undefined>(undefined);
  const shown = useRef<Shown>(new Map());
  const expect = useRef<Asking["expect"]>(undefined);
  // Whether it arrived is not known when the connection ends. Sending the same again counts once.
  const attempt = useRef({ said: "", key: "" });
  const act = useAct(p.op, () => ({ key: attempt.current.key, ...(expect.current ? { expect: expect.current } : {}) }), p.now);
  const [refused, setRefused] = useState(p.typed?.error ?? null);
  const subject = typeof p.editing === "string" ? p.editing : p.editing?.subject;
  const typed = useTyped(form, () => {
    const what = subject ?? p.about;
    if (what) return `${p.op} ${what}`;
    // Forms for the same action stand beside each other, such as one for each test. What they start with tells them apart.
    try {
      return `${p.op} ${location.pathname} ${JSON.stringify(p.input(new FormData(form.current ?? undefined)))}`;
    } catch {
      return `${p.op} ${location.pathname}`;
    }
  });
  const done = (output: Ops[O]["output"]) => {
    typed.sent();
    p.onDone?.(output);
  };

  const look = (): Clash[] => {
    const left = form.current ? bringIn(form.current) : [];
    setClashes((before) => (same(before, left) ? before : left));
    if (left.length > 0) {
      // The person chooses now, and saves again when they have.
      turn.current++;
      saving.current = false;
    }
    return left;
  };
  useEffect(() => {
    opened.current = current.at();
    shown.current = current.shown();
    if (!form.current) return;
    if (!p.typed) {
      const first = p.words && controlsOf(form.current).find((c) => c instanceof HTMLTextAreaElement || (c instanceof HTMLInputElement && c.type === "text"));
      if (first) fill(first, p.words ?? "");
      return;
    }
    const left = controlsOf(form.current);
    for (const { name, value, base } of p.typed.fields) {
      const at = left.findIndex((c) => c.name === name);
      const [control] = at < 0 ? [] : left.splice(at, 1);
      if (!control) continue;
      setValue(control, value);
      control.dataset.base = base;
    }
    // It changed a moment ago. That is taken in, and saved again unless it clashes with what is typed here.
    if (p.typed.error.refusal.code === "stale") {
      setRefused(null);
      void current.refresh().then(() => form.current?.requestSubmit());
    }
  }, []);
  // The fields have their new saved values after any drawing.
  useEffect(() => void look());

  const settle = (c: Clash, take: boolean) => {
    const theirs = c.control.dataset.now ?? "";
    if (take) setValue(c.control, theirs);
    c.control.dataset.base = theirs;
    look();
    c.control.focus();
  };
  const save = async (mine: number): Promise<void> => {
    for (let tries = 0; form.current && tries < 5; tries++) {
      const version = whole(form.current) ? current.at() : opened.current;
      await drawn();
      if (!form.current || turn.current !== mine || look().length > 0) return;
      expect.current = subject && version !== undefined ? { subject, version } : undefined;
      const input = p.input(new FormData(form.current));
      const said = JSON.stringify([input, expect.current]);
      if (attempt.current.said !== said) attempt.current = { said, key: crypto.randomUUID() };
      // Put away while it is saved, except when it is back already.
      const away = p.now && p.onAway && !p.typed && whole(form.current);
      if (away) {
        const fields = controlsOf(form.current).map((c) => ({ name: c.name, value: valueOf(c), base: baseOf(c) }));
        const saved = act.mutateAsync(input);
        p.onAway?.();
        await saved.then(done, async (error: Refused) => {
          // What was shown ahead has to be gone from the page first. Otherwise what was typed looks saved, and goes with it.
          await drawn();
          p.onBack?.({ fields, error });
        });
        return;
      }
      try {
        const output = await act.mutateAsync(input);
        done(output);
        return;
      } catch (e) {
        // An answer settles it, and the next try is another one.
        if (!(e instanceof Refused && UNKNOWN.includes(e.refusal.code))) attempt.current = { said: "", key: "" };
        if (!(e instanceof Refused && e.refusal.code === "stale")) return;
      }
      // It changed a moment ago. Take that in, and save again if it clashes with nothing typed here.
      if (tries < 4 || turn.current !== mine) act.reset();
      if (turn.current !== mine) return;
      await current.refresh();
      await drawn();
      if (!form.current || turn.current !== mine) return;
      if (!whole(form.current)) {
        const now = current.shown();
        const before = shown.current;
        opened.current = current.at();
        shown.current = now;
        // The change came before this opened, and was on screen by then. Some of the page was only read before it.
        if (unchanged(before, now)) continue;
        look();
        setOvertaken(true);
        return;
      }
    }
  };
  const submit = async (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    setMissing({ text: "", tries: 0 });
    if (saving.current || clashes.length > 0) return;
    saving.current = true;
    setRefused(null);
    setOvertaken(false);
    const mine = ++turn.current;
    await save(mine).finally(() => {
      if (turn.current === mine) saving.current = false;
    });
  };
  // What the browser would say in a bubble of its own, which screen readers miss, and which is in the browser's language.
  const refuse = (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    const c = e.target as Control;
    if (c !== form.current?.querySelector(":is(input, textarea, select):invalid")) return;
    c.setAttribute("aria-invalid", "true");
    c.addEventListener("input", () => c.removeAttribute("aria-invalid"), { once: true });
    c.focus();
    const text = c.validity.valueMissing ? t("Fill in “{field}” first.", { field: nameOf(c) }) : `${nameOf(c)}: ${c.validationMessage}`;
    setMissing((before) => ({ text, tries: before.tries + 1 }));
  };
  return (
    <form
      ref={form}
      className="form"
      onInvalidCapture={refuse}
      onSubmit={(e) => void submit(e)}
      onInput={typed.heard}
      onKeyDown={(e) => {
        if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) form.current?.requestSubmit();
      }}
    >
      {typed.back && <HereAgain onStartOver={typed.startOver} />}
      {p.children}
      {clashes.length > 0 && (
        <div className="notice boxed clashes" role="alert">
          <strong>{t("Someone else changed this too")}</strong>
          <p>{t("Nothing is lost. Choose which to keep, and then save.")}</p>
          {clashes.map((c) => (
            <div key={c.label} className="clash">
              <p>
                {c.label} <span className="muted">{t("is now")}</span>
              </p>
              <blockquote dir="auto">{c.theirs || t("empty")}</blockquote>
              <div className="actions">
                <button type="button" className="button" onClick={() => settle(c, false)}>
                  {t("Keep mine")}
                  <span className="unseen">{c.label}</span>
                </button>
                <button type="button" className="button" onClick={() => settle(c, true)}>
                  {t("Use theirs")}
                  <span className="unseen">{c.label}</span>
                </button>
              </div>
            </div>
          ))}
        </div>
      )}
      {overtaken && (
        <div className="notice boxed" role="alert">
          <strong>{t("Someone else changed this while you were editing")}</strong>
          <p>{t("What you typed is still here, and is not saved. To see their change, open this again in another tab. If you save now, yours replaces it.")}</p>
        </div>
      )}
      <RefusalText error={act.error ?? refused} />
      {missing.text && (
        <p key={missing.tries} className="refusal" role="alert">
          <TriangleAlert aria-hidden="true" />
          <span>{missing.text}</span>
        </p>
      )}
      {ops[p.op].destructive && <p className="muted">{p.lasting ?? t("This takes effect at once, and there is no undo.")}</p>}
      <div className="end">
        {p.onCancel && (
          <button type="button" className="button" onClick={p.onCancel}>
            {p.cancel ?? t("Close")}
          </button>
        )}
        <button type="submit" className="button primary" disabled={clashes.length > 0} aria-busy={act.isPending}>
          {p.submit ?? titleOf(p.op)}
        </button>
      </div>
    </form>
  );
}

/** What has to be filled in, by name, for showing an agent the request before there is one. */
const blank = (op: OpName) => Object.fromEntries(ops[op].needs.map((f) => [f, f.toUpperCase()]));

/** A button that opens a form in a dialog. It has the operation's name and key, like `Act`. */
/** `short`: what stands on the button where the page around it says the rest. It has to be a part of `label`. */
export function FormButton<O extends OpName>(p: Omit<FormProps<O>, "onCancel"> & { label?: string; short?: string; primary?: boolean; icon?: ReactNode; /** Only the icon, on a row that has more of these. */ compact?: boolean; /** A letter of its own, as for `Act`. */ letter?: string; /** Open from the start, for whoever was sent here to fill it in. */ begun?: boolean }) {
  const [open, setOpen] = useState(p.begun ?? false);
  const [typed, setTyped] = useState<Typed>();
  const [words, setWords] = useState<string>();
  const button = useRef<HTMLButtonElement>(null);
  const start = (begins?: string) => {
    setTyped(undefined);
    setWords(begins);
    setOpen(true);
  };
  const { label, short, primary, icon, compact, letter, begun: _begun, onDone, ...form } = p;
  const name = label ?? titleOf(p.op);
  const verb = verbOf(p.op);
  const keys = letter ?? (verb && verbs[verb].key);
  useCommand({ id: `form:${p.op}:${name}`, name, keys, icon, request: { op: p.op, input: blank(p.op) }, run: start });
  return (
    <>
      <button ref={button} type="button" className={compact ? "icon-button" : primary ? "button primary" : "button"} aria-keyshortcuts={keys} aria-haspopup="dialog" {...(short || compact ? { "aria-label": name } : {})} {...(compact ? { title: name } : {})} onClick={() => start()}>
        {icon}
        {!compact && (short ?? name)}
        {(primary || letter) && keys && <Keys keys={keys} seen />}
      </button>
      <Dialog open={open} label={name} onClose={() => setOpen(false)}>
        <Form
          {...(form as FormProps<O>)}
          typed={typed}
          words={words}
          onAway={() => setOpen(false)}
          onBack={(back) => {
            // Whoever left the page has no form to come back to.
            if (!button.current) return toast({ text: back.error.message, problem: true });
            setTyped(back);
            setOpen(true);
          }}
          onCancel={() => setOpen(false)}
          onDone={(output) => {
            setOpen(false);
            onDone?.(output);
          }}
        />
      </Dialog>
    </>
  );
}

/** Fields that few change, behind a line that says how they are now. Open while one of them is wrong, or for whoever was sent to them by the address. */
export function Part(p: { title: string; now: string; wrong?: boolean; id?: string; children: ReactNode }) {
  const { full } = usePrefs();
  const { hash } = useLocation();
  const sent = p.id !== undefined && hash === `#${p.id}`;
  const line = useRef<HTMLElement>(null);
  useEffect(() => {
    if (sent) line.current?.focus();
  }, [sent]);
  return (
    <details className="part" id={p.id} open={full || p.wrong || sent} onInvalidCapture={(e) => (e.currentTarget.open = true)}>
      <summary ref={line}>
        <span>{p.title}</span> <span className="muted" dir="auto">{p.now}</span>
      </summary>
      <fieldset aria-label={p.title}>{p.children}</fieldset>
    </details>
  );
}
