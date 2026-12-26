// Short messages about something that just happened, and the chance to undo it (QUAL-11).
import { X } from "lucide-react";
import { useEffect, useState, useSyncExternalStore } from "react";
import { Link } from "react-router";
import { plural, t } from "../text";
import { useCommand } from "./commands";

export type Toast = {
  text: string;
  problem?: boolean;
  /** Offered for `UNDO_SECONDS`, which the message states. */
  undo?: () => void;
  /** The page of what was made, for whoever stays where they are. */
  to?: string;
  /** What the link to it says, if not "Open". */
  label?: string;
};
export const UNDO_SECONDS = 30;

let shown: (Toast & { id: number })[] = [];
let last = 0;
const listeners = new Set<() => void>();
const set = (next: typeof shown) => {
  shown = next;
  for (const l of listeners) l();
};
export function toast(message: Toast): void {
  set([...shown.slice(-2), { ...message, id: ++last }]);
}
const drop = (id: number) => set(shown.filter((x) => x.id !== id));

function One(p: { toast: Toast & { id: number }; newest: boolean }) {
  const { id, text, undo, problem, to, label } = p.toast;
  const [left, setLeft] = useState(undo ? UNDO_SECONDS : to ? 12 : 6);
  const [held, setHeld] = useState(false);
  useEffect(() => {
    if (left <= 0) drop(id);
    if (held) return;
    const timer = setTimeout(() => setLeft(left - 1), 1000);
    return () => clearTimeout(timer);
  }, [left, held, id]);
  const go = () => {
    drop(id);
    undo?.();
  };
  useCommand(undo && p.newest ? { id: "undo", name: t("Undo: {what}", { what: text }), keys: "z", run: go } : null);
  return (
    <div
      className="toast"
      data-problem={problem}
      onMouseEnter={() => setHeld(true)}
      onMouseLeave={() => setHeld(false)}
      onFocus={() => setHeld(true)}
      onBlur={() => setHeld(false)}
    >
      <span dir="auto">{text}</span>
      {to && (
        <Link className="button" to={to} onClick={() => drop(id)}>
          {label ?? t("Open")}
        </Link>
      )}
      {undo && (
        <button type="button" className="button" onClick={go}>
          {t("Undo")}
          <span className="muted tabular" aria-hidden="true">
            {left}
          </span>
          <span className="unseen">{plural(UNDO_SECONDS, { one: "within {n} second", other: "within {n} seconds" })}</span>
        </button>
      )}
      <button type="button" className="icon-button" aria-label={t("Dismiss")} onClick={() => drop(id)}>
        <X aria-hidden="true" />
      </button>
    </div>
  );
}

/** Mounted once, by the shell. Always there, so that screen readers notice what appears in it. */
export function Toasts() {
  const all = useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
    () => shown,
  );
  return (
    <div className="toasts" role="status" aria-label={t("Messages")}>
      {all.map((x, i) => (
        <One key={x.id} toast={x} newest={i === all.length - 1} />
      ))}
    </div>
  );
}
