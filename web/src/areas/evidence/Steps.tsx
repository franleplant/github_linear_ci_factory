import { ChevronLeft, ChevronRight, RotateCcw } from "lucide-react";
import { type KeyboardEvent, useRef, useState } from "react";
import type { FailingCase } from "../../api/ops.gen";
import { t } from "../../text";
import { StatusMark } from "../../ui";
import { Snippet } from "./lines";
import { after, whose } from "./states";

/**
 * A failing case as steps that anyone can follow (EV-16): what happened, what each step changed, and
 * where it stopped being true. Opens at that point. The arrow keys go from step to step.
 */
export function Steps(p: { found: FailingCase; claim?: string | undefined; /** Shown in a message, where a heading would belong to nothing. */ aside?: boolean }) {
  // Under a claim, which has a heading of its own, it is one level deeper.
  const Title = p.aside ? "strong" : p.claim ? "h4" : "h3";
  const { steps } = p.found;
  const last = steps.length - 1;
  const broke = p.found.broke_at ?? undefined;
  const [at, setAt] = useState(Math.min(broke ?? last, last));
  const list = useRef<HTMLOListElement>(null);
  const go = (n: number) => {
    const to = Math.max(0, Math.min(last, n));
    setAt(to);
    list.current?.querySelectorAll<HTMLElement>("button")[to]?.focus();
  };
  const keys = (e: KeyboardEvent) => {
    const by = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key];
    if (by === undefined && e.key !== "Home" && e.key !== "End") return;
    e.preventDefault();
    go(by === undefined ? (e.key === "Home" ? 0 : last) : at + by);
  };
  const cells = after(p.found, at);
  const names = [...new Set(cells.map((c) => c.of ?? ""))];
  if (steps.length === 0) return p.found.replay ? <Snippet text={p.found.replay} label={t("How to repeat it")} /> : null;
  return (
    <div className="evidence-steps">
      <div className="steps-list">
        <ol ref={list} onKeyDown={keys} aria-label={t("Steps")}>
          {steps.map((s, n) => (
            <li key={n} data-broke={n === broke} data-past={n < at}>
              <button type="button" aria-current={n === at ? "step" : undefined} tabIndex={n === at ? 0 : -1} onClick={() => setAt(n)}>
                <span className="step-number">{n + 1}</span>
                <span dir="auto">{s.action || t("Start")}</span>
                <span className="mono muted">{whose(p.found, n)}</span>
              </button>
              {n === broke && (
                <StatusMark mark="failed" tone="bad">
                  {t("Here it no longer holds")}
                </StatusMark>
              )}
            </li>
          ))}
        </ol>
        {p.found.repeats_from != null && (
          <button type="button" className="button quiet" onClick={() => go(p.found.repeats_from ?? 0)}>
            <RotateCcw aria-hidden="true" />
            {t("Then back to step {n}, forever", { n: p.found.repeats_from + 1 })}
          </button>
        )}
      </div>
      <div className="state">
        <div className="state-head">
          <Title>{at === 0 ? t("At the start") : t("After step {n}", { n: at + 1 })}</Title>
          <span className="state-go">
            <button type="button" className="icon-button" aria-label={t("Step before")} disabled={at === 0} onClick={() => setAt(at - 1)}>
              <ChevronLeft aria-hidden="true" className="flip" />
            </button>
            <button type="button" className="icon-button" aria-label={t("Next step")} disabled={at === last} onClick={() => setAt(at + 1)}>
              <ChevronRight aria-hidden="true" className="flip" />
            </button>
          </span>
        </div>
        {cells.length === 0 ? (
          <p className="muted">{t("This step changes nothing that the tool shows.")}</p>
        ) : (
          <table aria-live="polite">
            <caption className="unseen">{t("Values after this step")}</caption>
            {names.map((of) => (
              <tbody key={of}>
                {of && (
                  <tr>
                    <th colSpan={2} scope="rowgroup" className="mono">
                      {of}
                    </th>
                  </tr>
                )}
                {cells
                  .filter((c) => (c.of ?? "") === of)
                  .map((c) => (
                    <tr key={c.name} data-changed={c.changed} data-within={Boolean(of)}>
                      <th scope="row" className="mono">
                        {c.name}
                      </th>
                      <td className="mono">
                        {c.was !== undefined && at > 0 && (
                          <>
                            <del>{c.was}</del> <span aria-hidden="true">→</span>{" "}
                          </>
                        )}
                        {c.changed ? <ins>{c.value}</ins> : c.value}
                      </td>
                    </tr>
                  ))}
              </tbody>
            ))}
          </table>
        )}
        {broke === at && p.claim && <p className="broken">{t("This contradicts: {claim}", { claim: p.claim })}</p>}
      </div>
    </div>
  );
}
