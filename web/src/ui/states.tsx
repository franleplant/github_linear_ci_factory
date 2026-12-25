// The states every view has: empty, loading, error, offline and no access (QUAL-8).
import type { UseQueryResult } from "@tanstack/react-query";
import { CloudOff, type LucideIcon, Lock, SearchX, TriangleAlert } from "lucide-react";
import { Link } from "react-router";
import { Fragment, type ReactNode, useEffect, useState } from "react";
import type { Refused } from "../api/client";
import { t } from "../text";

/** Says what is so and what to do next, where content would be. */
export function Notice(p: { title: string; icon?: LucideIcon; children?: ReactNode; state?: string; /** It is all there is on the page. */ alone?: boolean }) {
  return (
    <div className="notice" data-state={p.state ?? "empty"}>
      {p.icon && <p.icon aria-hidden="true" />}
      {p.alone ? <h1>{p.title}</h1> : <strong>{p.title}</strong>}
      {p.children}
    </div>
  );
}

/** Lines where content will be. Nothing for a moment first, because most answers are quicker. */
export function Waiting() {
  const [late, setLate] = useState(false);
  useEffect(() => {
    const timer = setTimeout(() => setLate(true), 120);
    return () => clearTimeout(timer);
  }, []);
  return (
    <div className="waiting" data-state="loading" data-late={late} role="status">
      <span className="unseen">{t("Loading")}</span>
      {[72, 88, 54, 80].map((w) => (
        <i key={w} style={{ inlineSize: `${w}%` }} />
      ))}
    </div>
  );
}

/** The rules that refused this, if any did (FAC-28). */
function rulesOf(e: Refused): string[] {
  const { rules } = (e.refusal.detail ?? {}) as { rules?: unknown };
  return Array.isArray(rules) ? rules.map((r: { rule: string }) => r.rule) : [];
}

export function RefusalText(p: { error: Refused | null }) {
  return p.error ? (
    <p className="refusal" role="alert">
      <TriangleAlert aria-hidden="true" />
      <span>
        {p.error.message}
        {rulesOf(p.error).map((r) => (
          <Fragment key={r}>
            {" "}
            <Link to={`/agents/rule/${encodeURIComponent(r)}`}>{t("Open the rule")}</Link>
          </Fragment>
        ))}
      </span>
    </p>
  ) : null;
}

const states: Record<string, { title: () => string; icon: LucideIcon; state: string }> = {
  not_found: { title: () => t("Not here"), icon: SearchX, state: "no-access" },
  forbidden: { title: () => t("No access"), icon: Lock, state: "no-access" },
  needs_person: { title: () => t("A person is needed"), icon: Lock, state: "no-access" },
  sign_in: { title: () => t("Sign in to see this"), icon: Lock, state: "no-access" },
  offline: { title: () => t("Offline"), icon: CloudOff, state: "offline" },
};

/**
 * Shows a read in every state it can be in. With `empty`, also what to say when there is nothing:
 * `<Loaded read={read} empty={(v) => v.items.length === 0 && <Notice …/>}>`.
 */
export function Loaded<T>(p: { read: UseQueryResult<T, Refused>; empty?: (value: T) => ReactNode; children: (value: T) => ReactNode }) {
  const { data, error, isPending, failureReason } = p.read;
  const gone = error && ["not_found", "forbidden", "sign_in"].includes(error.refusal.code);
  if (data !== undefined && !gone) return <>{p.empty?.(data) || p.children(data)}</>;
  const problem = error ?? failureReason;
  // It asked for too much at once, and asks again by itself in a moment.
  if (isPending && (!problem || problem.refusal.code === "too_many")) return <Waiting />;
  const s = states[problem?.refusal.code ?? ""];
  return (
    <div role="alert">
      <Notice title={s?.title() ?? t("This did not load")} icon={s?.icon ?? TriangleAlert} state={s?.state ?? "error"}>
        <p>{problem?.message}</p>
        <button type="button" className="button" onClick={() => void p.read.refetch()}>
          {t("Try again")}
        </button>
      </Notice>
    </div>
  );
}
