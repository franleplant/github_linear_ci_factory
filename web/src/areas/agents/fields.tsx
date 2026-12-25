// Fields that change what is shown at once, for editors where a form and a drawing or a text are
// the same thing. Forms that are sent when they are done use those of `ui`.
import { Plus, X } from "lucide-react";
import { type ReactNode, useEffect, useId, useRef, useState } from "react";
import { useLocation } from "react-router";
import { t } from "../../text";
import { type Option, usePrefs } from "../../ui";

type Shared = { label: string; hint?: string | undefined; problem?: string | undefined };

export function Labelled(p: Shared & { children: (id: string) => ReactNode }) {
  const id = useId();
  return (
    <div className="field">
      <label htmlFor={id}>{p.label}</label>
      {p.hint && <p className="hint">{p.hint}</p>}
      {p.children(id)}
      {p.problem && <p className="refusal">{p.problem}</p>}
    </div>
  );
}
type OfText = Shared & { value: string; onChange: (value: string) => void; mono?: boolean; rows?: number; required?: boolean; suggest?: string[]; placeholder?: string };
export function Line(p: OfText) {
  const list = useId();
  return (
    <Labelled label={p.label} hint={p.hint} problem={p.problem}>
      {(id) => {
        const shared = { id, value: p.value, required: p.required, placeholder: p.placeholder, dir: p.mono ? "ltr" : "auto", spellCheck: !p.mono, className: p.mono ? "mono" : undefined };
        if (p.rows) return <textarea {...shared} rows={p.rows} onChange={(e) => p.onChange(e.target.value)} />;
        return (
          <>
            <input {...shared} autoComplete="off" list={p.suggest ? list : undefined} onChange={(e) => p.onChange(e.target.value)} />
            {p.suggest && (
              <datalist id={list}>
                {p.suggest.map((s) => (
                  <option key={s} value={s} />
                ))}
              </datalist>
            )}
          </>
        );
      }}
    </Labelled>
  );
}
/** A number, or nothing. */
export function Amount(p: Shared & { value: number | null | undefined; onChange: (value: number | null) => void; least?: number; any?: boolean; without?: string }) {
  return (
    <Labelled label={p.label} hint={p.hint} problem={p.problem}>
      {(id) => <input id={id} type="number" min={p.least ?? 0} step={p.any ? "any" : 1} placeholder={p.without} value={p.value ?? ""} onChange={(e) => p.onChange(e.target.value.trim() === "" ? null : Number(e.target.value))} />}
    </Labelled>
  );
}
export function Choose<T extends string>(p: Shared & { value: T; options: (Option & { value: T })[]; onChange: (value: T) => void }) {
  return (
    <Labelled label={p.label} hint={p.hint} problem={p.problem}>
      {(id) => (
        <select id={id} value={p.value} onChange={(e) => p.onChange(e.target.value as T)}>
          {!p.options.some((o) => o.value === p.value) && <option value={p.value}>{p.value || t("Choose one")}</option>}
          {p.options.map((o) => (
            <option key={o.value} value={o.value}>
              {o.name}
            </option>
          ))}
        </select>
      )}
    </Labelled>
  );
}
export function Tick(p: { label: ReactNode; hint?: string; value: boolean; onChange: (value: boolean) => void }) {
  const id = useId();
  return (
    <div className="check">
      <input id={id} type="checkbox" checked={p.value} onChange={(e) => p.onChange(e.target.checked)} />
      <label htmlFor={id}>{p.label}</label>
      {p.hint && <p className="hint">{p.hint}</p>}
    </div>
  );
}
/** Several short texts, one on each line. */
export function Several(p: Shared & { value: string[] | undefined; onChange: (value: string[]) => void; mono?: boolean }) {
  // Kept as typed, so that a new line does not disappear while it is empty.
  const [typed, setTyped] = useState((p.value ?? []).join("\n"));
  const read = (text: string) => text.split("\n").map((x) => x.trim()).filter(Boolean);
  const shown = read(typed).join("\n") === (p.value ?? []).join("\n") ? typed : (p.value ?? []).join("\n");
  return (
    <Line
      label={p.label}
      hint={p.hint ?? t("One on each line.")}
      problem={p.problem}
      rows={2}
      mono={p.mono ?? false}
      value={shown}
      onChange={(text) => {
        setTyped(text);
        p.onChange(read(text));
      }}
    />
  );
}
/** Names with values, such as headers. */
export function Pairs(p: { label: string; name: string; value: Record<string, string> | undefined; onChange: (value: Record<string, string>) => void }) {
  const all = Object.entries(p.value ?? {});
  const set = (next: [string, string][]) => p.onChange(Object.fromEntries(next));
  const [adding, setAdding] = useState("");
  return (
    <fieldset className="pairs">
      <legend>{p.label}</legend>
      {all.map(([k, v], i) => (
        <div key={k}>
          <label>
            <span className="mono small">{k}</span>
            <input className="mono" dir="ltr" value={v} onChange={(e) => set(all.map((x, n) => (n === i ? [k, e.target.value] : x)))} />
          </label>
          <button type="button" className="icon-button" aria-label={t("Remove {name}", { name: k })} onClick={() => set(all.filter((_, n) => n !== i))}>
            <X aria-hidden="true" />
          </button>
        </div>
      ))}
      <div>
        <label>
          <span className="small muted">{p.name}</span>
          <input
            className="mono"
            dir="ltr"
            value={adding}
            onChange={(e) => setAdding(e.target.value.trim())}
            onKeyDown={(e) => {
              if (e.key !== "Enter") return;
              e.preventDefault();
              if (adding) set([...all, [adding, ""]]);
              setAdding("");
            }}
          />
        </label>
        <button
          type="button"
          className="icon-button"
          aria-label={t("Add")}
          disabled={!adding || adding in (p.value ?? {})}
          onClick={() => {
            set([...all, [adding, ""]]);
            setAdding("");
          }}
        >
          <Plus aria-hidden="true" />
        </button>
      </div>
    </fieldset>
  );
}
/** A value of any kind. What reads as JSON is that, and anything else is text. */
export function Anything(p: Shared & { value: unknown; onChange: (value: unknown) => void; text: boolean; required?: boolean }) {
  const write = (v: unknown) => (v === undefined || v === null ? "" : typeof v === "string" ? v : JSON.stringify(v, null, 1).replace(/\n\s*/g, " "));
  const read = (s: string): unknown => {
    if (s === "") return undefined;
    if (p.text) return s;
    try {
      return JSON.parse(s) as unknown;
    } catch {
      return s;
    }
  };
  const [typed, setTyped] = useState(write(p.value));
  const shown = JSON.stringify(read(typed)) === JSON.stringify(p.value ?? undefined) ? typed : write(p.value);
  return (
    <Line
      label={p.label}
      hint={p.hint}
      problem={p.problem}
      required={p.required ?? false}
      mono={!p.text}
      {...(shown.length > 40 || shown.includes("\n") ? { rows: 3 } : {})}
      value={shown}
      onChange={(s) => {
        setTyped(s);
        p.onChange(read(s));
      }}
    />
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
    <details className="part" id={p.id} open={full || p.wrong || sent}>
      <summary ref={line}>
        <span>{p.title}</span> <span className="muted" dir="auto">{p.now}</span>
      </summary>
      <fieldset aria-label={p.title}>{p.children}</fieldset>
    </details>
  );
}
