import { Check, type LucideIcon } from "lucide-react";
import { type MouseEvent, type ReactNode, useRef, useState } from "react";
import { type Asking, type Now, type Refused, asMcp, plainly, titleOf, useAct, usePreview, useStart } from "../api/client";
import { type OpName, type Ops, events, ops } from "../api/ops.gen";
import { plural, t } from "../text";
import { useStay } from "./arrival";
import { Keys, useCommand } from "./commands";
import { Dialog } from "./dialog";
import { TextField } from "./form";
import { RefusalText } from "./states";
import { UNDO_SECONDS, toast } from "./toast";
import { verbOf, verbs } from "./verbs";

type Undo = { [O in OpName]: { op: O; input: Ops[O]["input"] } }[OpName];

export type ActProps<O extends OpName> = {
  op: O;
  input: Ops[O]["input"];
  /** The operation's title, if left out. Keep it unless the page makes something shorter clear. */
  label?: string;
  /** What it is done to, where the same button is in a list several times. Read out, not shown. */
  of?: string;
  icon?: LucideIcon;
  primary?: boolean;
  /** A letter of its own, where one page asks the same of many things in turn. It is shown on the button. */
  keys?: string;
  /** Only the icon is shown. */
  compact?: boolean;
  /** The version the person was looking at, so a change they have not seen is not lost (QUAL-10). */
  expect?: Asking["expect"];
  /** Repeating it with the same key has no further effect. Only where another asked for it with one. */
  asKey?: string;
  /** The suggestion of a model that pressing this agrees to. */
  suggestion?: string | undefined;
  /** What to say when it is done, where the page does not show that by itself. */
  done?: string;
  /** A page that the message that it is done leads to, such as the one of what it made. */
  leads?: (output: Ops[O]["output"]) => { to: string; label?: string } | undefined;
  /** What to say before it is done, if it is not simply final. */
  asks?: string;
  /**
   * For what is final and takes nothing away: what happens, and how to put it right later. It is asked
   * without alarm, and Enter goes ahead.
   */
  ahead?: string;
  /** How to take it back. Without this, a destructive action says that it is final and asks first. */
  undo?: (output: Ops[O]["output"]) => Undo;
  onDone?: (output: Ops[O]["output"]) => void;
  /** Shows what it does before the server has answered. Only where the server hardly ever refuses. */
  now?: Now<O> | undefined;
  /** For taking something away from someone: asks for the reason first, and puts it in the input. */
  why?: (why: string, field: (name: string) => string) => Ops[O]["input"];
  /** What else there is to decide with it, above the reason if there is one. `why` gets it by name. */
  fields?: ReactNode;
};

/** What a destructive action would do, and a last chance to stop. The server is asked if it would refuse. */
function Confirm<O extends OpName>(p: { act: ActProps<O>; name: string; open: boolean; pending: boolean; onClose: () => void; onYes: (input: Ops[O]["input"]) => void }) {
  const query = usePreview(p.act.op, p.act.input, p.open);
  const reason = useRef<HTMLDivElement>(null);
  const counts = new Map<string, number>();
  for (const e of query.data ?? []) counts.set(e.kind, (counts.get(e.kind) ?? 0) + 1);
  const { ahead } = p.act;
  const typed = (name: string) => reason.current?.querySelector<HTMLInputElement>(`input[name="${name}"]`)?.value ?? "";
  return (
    <Dialog open={p.open} label={p.name} onClose={p.onClose} alert>
      <div className="dialog-body">
        <p>{p.act.asks ?? ahead ?? plainly(ops[p.act.op].about)}</p>
        {!p.act.asks && !ahead && <p>{t("This cannot be undone.")}</p>}
        {counts.size > 0 && (
          <details>
            <summary className="muted">{t("What goes on record")}</summary>
            <ul className="effects">
              {[...counts].map(([kind, n]) => (
                <li key={kind}>
                  {t(events[kind] ?? kind)} {n > 1 && <span className="muted">{plural(n, { one: "{n} time", other: "{n} times" })}</span>}
                </li>
              ))}
            </ul>
          </details>
        )}
        {(p.act.why || p.act.fields) && (
          <div ref={reason} className="confirm-fields">
            {p.act.fields}
            {p.act.why && <TextField name="why" label={t("Why")} tell={t("Whoever loses access is shown this and your name.")} maxLength={500} />}
          </div>
        )}
        <RefusalText error={query.error} />
      </div>
      <footer className="end">
        <button type="button" className="button" autoFocus={!ahead} onClick={p.onClose}>
          {t("Keep things as they are")}
        </button>
        <button type="button" className={ahead ? "button primary" : "button danger"} autoFocus={ahead !== undefined} aria-disabled={p.pending || query.isPending || query.isError} onClick={() => !(p.pending || query.isPending || query.isError) && p.onYes(p.act.why ? p.act.why(typed("why"), typed) : p.act.input)}>
          {p.name}
        </button>
      </footer>
    </Dialog>
  );
}

/**
 * A button for one operation. It has the operation's name and key, is in the command menu while
 * it is on screen, and says why when it is refused. Alt-click copies the same request for an
 * agent (MCP-4).
 */
export function Act<O extends OpName>(p: ActProps<O>) {
  const act = useAct(p.op, () => ({ ...(p.expect ? { expect: p.expect } : {}), ...(p.asKey ? { key: p.asKey } : {}), ...(p.suggestion ? { suggestion: p.suggestion } : {}) }), p.now);
  const start = useStart();
  const box = useStay();
  const [asking, setAsking] = useState(false);
  const [copied, setCopied] = useState(false);
  const [mouse, setMouse] = useState(false);
  const undoable = p.undo && t("Can be undone for {n} seconds.", { n: UNDO_SECONDS });
  const name = p.label ?? titleOf(p.op);
  const verb = verbOf(p.op);
  const keys = p.keys ?? (verb && verbs[verb].key);

  const run = (input: Ops[O]["input"]) => {
    act.mutate(input, {
      onSuccess: (output) => {
        setAsking(false);
        const undo = p.undo?.(output);
        if (undo)
          toast({
            text: p.done ?? t("{action}: done", { action: name }),
            undo: () => void start(undo.op, undo.input).catch((e: Refused) => toast({ text: e.refusal.message, problem: true })),
          });
        else if (p.done) {
          toast({ text: p.done, ...p.leads?.(output) });
        }
        p.onDone?.(output);
      },
      onError: (e) => {
        setAsking(false);
        // It was done with a key, and the button that says why not is folded away. Or what it seemed
        // to do took the button away, and with it the place for the reason.
        if (box.current ? !box.current.checkVisibility() : p.now) toast({ text: (e as Refused).refusal.message, problem: true });
      },
    });
  };
  const asks = p.why !== undefined || (ops[p.op].destructive && !p.undo);
  const press = () => {
    if (act.isPending) return;
    if (asks) setAsking(true);
    else run(p.input);
  };
  const click = async (e: MouseEvent) => {
    if (!e.altKey) return press();
    await navigator.clipboard.writeText(asMcp(p.op, p.input));
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };
  useCommand({ id: `act:${p.op}:${JSON.stringify(p.input)}`, name, keys, request: { op: p.op, input: p.input }, run: press, icon: p.icon && <p.icon aria-hidden="true" /> });

  const Icon = copied ? Check : p.icon;
  return (
    <span className="act" ref={box}>
      <button
        type="button"
        className={p.compact ? "icon-button" : p.primary ? "button primary" : "button"}
        aria-disabled={act.isPending}
        aria-busy={act.isPending}
        aria-label={p.compact ? [name, p.of].filter(Boolean).join(" ") : undefined}
        aria-keyshortcuts={keys}
        // The hint is for a mouse alone, so nobody has to hear it at every button.
        onPointerEnter={(e) => setMouse(e.pointerType === "mouse")}
        onPointerLeave={() => setMouse(false)}
        title={mouse ? [undoable, t("Alt-click copies the MCP request.")].filter(Boolean).join(" ") : undefined}
        aria-description={undoable}
        onClick={(e) => void click(e)}
      >
        {Icon && <Icon aria-hidden="true" />}
        {!p.compact && (copied ? t("Copied") : name)}
        {p.of && <bdi className="unseen">{p.of}</bdi>}
        {!p.compact && (p.primary || p.keys) && keys && <Keys keys={keys} seen />}
      </button>
      <RefusalText error={act.error as Refused | null} />
      {asks && (
        <Confirm act={p} name={name} open={asking} pending={act.isPending} onClose={() => setAsking(false)} onYes={run} />
      )}
    </span>
  );
}

/**
 * The question before a destructive action that was chosen from a menu. It is asked while this is
 * on the page.
 */
export function Asked<O extends OpName>(p: { op: O; input: Ops[O]["input"]; label?: string; asks?: string; done?: string; onClose: () => void }) {
  const act = useAct(p.op);
  const run = () =>
    act.mutate(p.input, {
      onSuccess: () => p.done && toast({ text: p.done }),
      onError: (e) => toast({ text: e.message, problem: true }),
      onSettled: p.onClose,
    });
  return <Confirm act={{ op: p.op, input: p.input, ...(p.asks ? { asks: p.asks } : {}) }} name={p.label ?? titleOf(p.op)} open pending={act.isPending} onClose={p.onClose} onYes={run} />;
}
