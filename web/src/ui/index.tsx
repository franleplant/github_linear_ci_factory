// Shared pieces. Areas use these and do not make their own, so every view has the same states
// (QUAL-8) and moving between areas never feels like changing products (NAV-1).
import { type ReactNode, useEffect, useRef, useState } from "react";
import type { UseQueryResult } from "@tanstack/react-query";
import { asMcp, type Refused, titleOf, useAct } from "../api/client";
import type { OpName, Ops } from "../api/ops.gen";

export function Notice(p: { title: string; children?: ReactNode }) {
  return (
    <div className="notice">
      <strong>{p.title}</strong>
      {p.children}
    </div>
  );
}

export function RefusalText(p: { error: Refused | null }) {
  return p.error ? (
    <p className="refusal small" role="alert">
      {p.error.message}
    </p>
  ) : null;
}

/** Shows a read in every state it can be in. */
export function Loaded<T>(p: { read: UseQueryResult<T, Refused>; children: (value: T) => ReactNode }) {
  const { data, error, isPending } = p.read;
  if (data !== undefined) return <>{p.children(data)}</>;
  if (isPending && !error) return <Notice title="Loading" />;
  const code = error?.refusal.code;
  const title = code === "not_found" ? "Not here" : code === "forbidden" ? "No access" : code === "offline" ? "Offline" : "This did not load";
  return (
    <Notice title={title}>
      <p>{error?.message}</p>
      <button type="button" className="button" onClick={() => void p.read.refetch()}>
        Try again
      </button>
    </Notice>
  );
}

/** A button for one operation. Alt-click copies the same request for an agent (MCP-4). */
export function Act<O extends OpName>(p: {
  op: O;
  input: Ops[O]["input"];
  label?: string;
  primary?: boolean;
  onDone?: (output: Ops[O]["output"]) => void;
}) {
  const act = useAct(p.op, p.input);
  const [copied, setCopied] = useState(false);
  const click = async (alt: boolean) => {
    if (alt) {
      await navigator.clipboard.writeText(asMcp(p.op, p.input));
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } else act.mutate(p.input, { onSuccess: (o) => p.onDone?.(o) });
  };
  return (
    <span>
      <button
        type="button"
        className={p.primary ? "button primary" : "button"}
        disabled={act.isPending}
        title="Alt-click to copy the MCP request"
        onClick={(e) => void click(e.altKey)}
      >
        {copied ? "Copied" : (p.label ?? titleOf(p.op))}
      </button>
      <RefusalText error={act.error} />
    </span>
  );
}

export function Dialog(p: { open: boolean; label: string; onClose: () => void; children: ReactNode }) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    if (p.open && !ref.current?.open) ref.current?.showModal();
    if (!p.open) ref.current?.close();
  }, [p.open]);
  return (
    <dialog ref={ref} aria-label={p.label} onClose={p.onClose} onClick={(e) => e.target === ref.current && p.onClose()}>
      {p.open && p.children}
    </dialog>
  );
}

const marks = {
  empty: <circle cx="7" cy="7" r="5.2" fill="none" stroke="currentColor" strokeWidth="1.5" />,
  dashed: <circle cx="7" cy="7" r="5.2" fill="none" stroke="currentColor" strokeWidth="1.5" strokeDasharray="2 2" />,
  half: (
    <>
      <circle cx="7" cy="7" r="5.2" fill="none" stroke="currentColor" strokeWidth="1.5" />
      <path d="M7 3.8a3.2 3.2 0 0 1 0 6.4z" fill="currentColor" />
    </>
  ),
  done: (
    <>
      <circle cx="7" cy="7" r="6" fill="currentColor" />
      <path d="M4.3 7.2l1.9 1.9 3.6-4" fill="none" stroke="var(--surface)" strokeWidth="1.5" />
    </>
  ),
  crossed: <path d="M3 3l8 8M11 3l-8 8" stroke="currentColor" strokeWidth="1.6" />,
};
/** A state as a shape and a word, never as color alone. */
export function StatusMark(p: { mark: keyof typeof marks; tone?: "active" | "wait"; children: ReactNode }) {
  return (
    <span className="status" data-tone={p.tone}>
      <svg viewBox="0 0 14 14" aria-hidden="true">
        {marks[p.mark]}
      </svg>
      {p.children}
    </span>
  );
}
