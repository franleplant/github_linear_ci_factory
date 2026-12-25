import { ChevronDown, TriangleAlert } from "lucide-react";
import { type FormEvent, type ReactNode, useEffect, useId, useRef, useState } from "react";
import { ComboBox, Input, Button as Press, ListBox, ListBoxItem, Popover } from "react-aria-components";
import { type Asking, type Now, Refused, type Shown, titleOf, unchanged, useAct, useCurrent } from "../api/client";
import { type OpName, type Ops, ops } from "../api/ops.gen";
import { t } from "../text";
import { Keys, useCommand } from "./commands";
import { Dialog } from "./dialog";
import { NamingArea } from "./naming";
import { RefusalText } from "./states";
import { toast } from "./toast";
import { verbOf, verbs } from "./verbs";

type FieldProps = {
  name: string;
  /** What someone else wrote goes in `bdi`. */
  label: ReactNode;
  /** Shown under the label: what it is for, or the form it takes. */
  hint?: ReactNode;
  required?: boolean;
  autoFocus?: boolean;
};

function Labelled(p: { label: ReactNode; hint?: ReactNode; id: string; required?: boolean | undefined; search?: boolean; children: ReactNode }) {
  return (
    <div className="field">
      <label htmlFor={p.id}>
        {p.label} {!p.required && !p.search && <span className="muted">{t("optional")}</span>}
      </label>
      {p.hint && (
        <p className="hint" id={`${p.id}-hint`}>
          {p.hint}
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
    "aria-describedby": p.hint ? `${id}-hint` : undefined,
  };
  return (
    <Labelled label={p.label} hint={p.hint} id={id} required={p.required} search={p.type === "search"}>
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

export type Option = { value: string; name: string; note?: string };

/** One of a few. For many, or ones that need finding, use `Picker`. */
/** With `choose`, nothing is chosen at first, for what nobody should decide by leaving it as it is. */
export function SelectField(p: FieldProps & { options: Option[]; defaultValue?: string; choose?: boolean; onChange?: (value: string) => void }) {
  const id = useId();
  return (
    <Labelled label={p.label} hint={p.hint} id={id} required>
      <select id={id} name={p.name} onChange={(e) => p.onChange?.(e.target.value)} defaultValue={p.choose ? "" : p.defaultValue} data-now={p.choose ? "" : (p.defaultValue ?? p.options[0]?.value)} required={p.choose || p.required} aria-describedby={p.hint ? `${id}-hint` : undefined}>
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

export function CheckField(p: { name: string; label: ReactNode; hint?: ReactNode; defaultChecked?: boolean; onChange?: (checked: boolean) => void }) {
  const id = useId();
  return (
    <div className="check">
      <input type="checkbox" data-now={String(p.defaultChecked ?? false)} id={id} name={p.name} onChange={(e) => p.onChange?.(e.target.checked)} defaultChecked={p.defaultChecked} aria-describedby={p.hint ? `${id}-hint` : undefined} />
      <label htmlFor={id}>{p.label}</label>
      {p.hint && (
        <p className="hint" id={`${id}-hint`}>
          {p.hint}
        </p>
      )}
    </div>
  );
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
      <span className="label" aria-hidden="true">
        {p.label}
      </span>
      <div className="with-button">
        <Input autoFocus={round > 0} placeholder={p.placeholder ?? t("Type to find")} dir="auto" />
        <Press className="icon-button" aria-label={t("Show all")}>
          <ChevronDown aria-hidden="true" />
        </Press>
      </div>
      <Popover className="popover">
        <ListBox<Option & { id: string }> className="options" renderEmptyState={() => <p className="nothing">{p.waiting ? t("Loading") : t("Nothing matches.")}</p>}>
          {(o) => (
            <ListBoxItem className="option" textValue={o.name}>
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
  children: ReactNode;
};
/** What was typed in a form that was put away while it is saved, and why it is back. */
type Typed = { fields: { name: string; value: string; base: string }[]; error: Refused };
type Away = { onAway?: () => void; onBack?: (typed: Typed) => void; typed?: Typed | undefined };

type Control = HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement;
const isCheck = (c: Control): c is HTMLInputElement => c.type === "checkbox";
const valueOf = (c: Control): string => (isCheck(c) ? String(c.checked) : c.value);
const setValue = (c: Control, value: string): void => {
  if (isCheck(c)) c.checked = value === "true";
  else c.value = value;
};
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
/** Long enough for what was read to be on the screen. */
const drawn = () => new Promise((r) => setTimeout(r, 20));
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
  const act = useAct(p.op, () => (expect.current ? { expect: expect.current } : {}), p.now);
  const [refused, setRefused] = useState(p.typed?.error ?? null);
  const subject = typeof p.editing === "string" ? p.editing : p.editing?.subject;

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
    if (!p.typed || !form.current) return;
    const left = [...form.current.querySelectorAll<Control>("[data-now]")];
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
      // Put away while it is saved, except when it is back already.
      const away = p.now && p.onAway && !p.typed && whole(form.current);
      if (away) {
        const fields = [...form.current.querySelectorAll<Control>("[data-now]")].map((c) => ({ name: c.name, value: valueOf(c), base: c.dataset.base ?? c.dataset.now ?? "" }));
        const saved = act.mutateAsync(input);
        p.onAway?.();
        await saved.then(p.onDone, async (error: Refused) => {
          // What was shown ahead has to be gone from the page first. Otherwise what was typed looks saved, and goes with it.
          await drawn();
          p.onBack?.({ fields, error });
        });
        return;
      }
      try {
        const output = await act.mutateAsync(input);
        p.onDone?.(output);
        return;
      } catch (e) {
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
      onKeyDown={(e) => {
        if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) form.current?.requestSubmit();
      }}
    >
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
export function FormButton<O extends OpName>(p: Omit<FormProps<O>, "onCancel"> & { label?: string; short?: string; primary?: boolean; icon?: ReactNode; /** Only the icon, on a row that has more of these. */ compact?: boolean }) {
  const [open, setOpen] = useState(false);
  const [typed, setTyped] = useState<Typed>();
  const button = useRef<HTMLButtonElement>(null);
  const start = () => {
    setTyped(undefined);
    setOpen(true);
  };
  const { label, short, primary, icon, compact, onDone, ...form } = p;
  const name = label ?? titleOf(p.op);
  const verb = verbOf(p.op);
  const keys = verb && verbs[verb].key;
  useCommand({ id: `form:${p.op}:${name}`, name, keys, icon, request: { op: p.op, input: blank(p.op) }, run: start });
  return (
    <>
      <button ref={button} type="button" className={compact ? "icon-button" : primary ? "button primary" : "button"} aria-keyshortcuts={keys} aria-haspopup="dialog" {...(short || compact ? { "aria-label": name } : {})} {...(compact ? { title: name } : {})} onClick={start}>
        {icon}
        {!compact && (short ?? name)}
        {primary && keys && <Keys keys={keys} seen />}
      </button>
      <Dialog open={open} label={name} onClose={() => setOpen(false)}>
        <Form
          {...(form as FormProps<O>)}
          typed={typed}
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
