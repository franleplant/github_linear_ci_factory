import { ChevronDown } from "lucide-react";
import { type FormEvent, type ReactNode, useEffect, useId, useRef, useState } from "react";
import { ComboBox, Input, Button as Press, ListBox, ListBoxItem, Popover } from "react-aria-components";
import { type Asking, titleOf, useAct } from "../api/client";
import type { OpName, Ops } from "../api/ops.gen";
import { t } from "../text";
import { useCommand } from "./commands";
import { Dialog } from "./dialog";
import { RefusalText } from "./states";
import { verbOf, verbs } from "./verbs";

type FieldProps = {
  name: string;
  label: string;
  /** Shown under the label: what it is for, or the form it takes. */
  hint?: string;
  required?: boolean;
  autoFocus?: boolean;
};

function Labelled(p: { label: string; hint?: string | undefined; id: string; required?: boolean | undefined; children: ReactNode }) {
  return (
    <div className="field">
      <label htmlFor={p.id}>
        {p.label} {!p.required && <span className="muted">{t("optional")}</span>}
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

/** One line of text, or several with `rows`. */
export function TextField(
  p: FieldProps & { defaultValue?: string; rows?: number; maxLength?: number; type?: "text" | "password" | "email" | "url" | "number" | "date"; autoComplete?: string; mono?: boolean; pattern?: string },
) {
  const id = useId();
  const shared = {
    id,
    name: p.name,
    required: p.required,
    autoFocus: p.autoFocus,
    defaultValue: p.defaultValue,
    maxLength: p.maxLength,
    autoComplete: p.autoComplete ?? "off",
    dir: "auto",
    className: p.mono ? "mono" : undefined,
    "aria-describedby": p.hint ? `${id}-hint` : undefined,
  };
  return (
    <Labelled label={p.label} hint={p.hint} id={id} required={p.required}>
      {p.rows ? <textarea {...shared} rows={p.rows} /> : <input {...shared} type={p.type ?? "text"} pattern={p.pattern} max={p.type === "date" ? LAST_DAY : undefined} />}
    </Labelled>
  );
}

export type Option = { value: string; name: string; note?: string };

/** One of a few. For many, or ones that need finding, use `Picker`. */
export function SelectField(p: FieldProps & { options: Option[]; defaultValue?: string }) {
  const id = useId();
  return (
    <Labelled label={p.label} hint={p.hint} id={id} required>
      <select id={id} name={p.name} defaultValue={p.defaultValue} aria-describedby={p.hint ? `${id}-hint` : undefined}>
        {p.options.map((o) => (
          <option key={o.value} value={o.value}>
            {o.name}
          </option>
        ))}
      </select>
    </Labelled>
  );
}

export function CheckField(p: { name: string; label: string; hint?: string; defaultChecked?: boolean }) {
  const id = useId();
  return (
    <div className="check">
      <input type="checkbox" id={id} name={p.name} defaultChecked={p.defaultChecked} aria-describedby={p.hint ? `${id}-hint` : undefined} />
      <label htmlFor={id}>{p.label}</label>
      {p.hint && (
        <p className="hint" id={`${id}-hint`}>
          {p.hint}
        </p>
      )}
    </div>
  );
}

/** Finds one of many by typing. Use `name` in a form, or `onPick` to act at once. */
export function Picker(p: { label: string; options: Option[]; name?: string; onPick?: (value: string) => void; placeholder?: string; busy?: boolean; required?: boolean }) {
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
        setRound(round + 1);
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
        <ListBox<Option & { id: string }> className="options" renderEmptyState={() => <p className="nothing">{t("Nothing matches.")}</p>}>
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
  /** The object being edited and its version now, from a read that stays current. The form remembers the version it opened with. */
  editing?: NonNullable<Asking["expect"]>;
  submit?: string;
  onDone?: (output: Ops[O]["output"]) => void;
  onCancel?: () => void;
  children: ReactNode;
};

/**
 * A form for one operation. What was typed stays until it is saved. If the object changes while
 * someone edits it, they are told and choose, so nobody's change disappears silently (QUAL-10).
 */
export function Form<O extends OpName>(p: FormProps<O>) {
  const [base, setBase] = useState(p.editing);
  const act = useAct(p.op, base ? { expect: base } : {});
  const form = useRef<HTMLFormElement>(null);
  const stale = act.error?.refusal.code === "stale" || (base && p.editing && p.editing.version > base.version);
  const submit = (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    if (act.isPending) return;
    act.mutate(p.input(new FormData(e.currentTarget)), p.onDone ? { onSuccess: p.onDone } : {});
  };
  return (
    <form
      ref={form}
      className="form"
      onSubmit={submit}
      onKeyDown={(e) => {
        if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) form.current?.requestSubmit();
      }}
    >
      {p.children}
      {stale && !act.isPending ? (
        <div className="notice boxed" role="alert">
          <strong>{t("This changed while you were editing")}</strong>
          <p>{t("What you typed is kept here and not saved. Look at the current version, then save yours over it, or close this to keep theirs.")}</p>
          <button
            type="button"
            className="button"
            onClick={() => {
              setBase(p.editing);
              act.reset();
            }}
          >
            {t("I have seen it, let me save mine")}
          </button>
        </div>
      ) : (
        <RefusalText error={act.error} />
      )}
      <div className="end">
        {p.onCancel && (
          <button type="button" className="button" onClick={p.onCancel}>
            {t("Close")}
          </button>
        )}
        <button type="submit" className="button primary" disabled={Boolean(stale)} aria-busy={act.isPending}>
          {p.submit ?? titleOf(p.op)}
        </button>
      </div>
    </form>
  );
}

/** A button that opens a form in a dialog. It has the operation's name and key, like `Act`. */
export function FormButton<O extends OpName>(p: Omit<FormProps<O>, "onCancel"> & { label?: string; primary?: boolean; icon?: ReactNode }) {
  const [open, setOpen] = useState(false);
  const { label, primary, icon, onDone, ...form } = p;
  const name = label ?? titleOf(p.op);
  const verb = verbOf(p.op);
  const keys = verb && verbs[verb].key;
  useCommand({ id: `form:${p.op}:${name}`, name, keys, icon, run: () => setOpen(true) });
  return (
    <>
      <button type="button" className={primary ? "button primary" : "button"} aria-keyshortcuts={keys} aria-haspopup="dialog" onClick={() => setOpen(true)}>
        {icon}
        {name}
        {primary && keys && <kbd className="keys">{keys.toUpperCase()}</kbd>}
      </button>
      <Dialog open={open} label={name} onClose={() => setOpen(false)}>
        <Form
          {...(form as FormProps<O>)}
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
