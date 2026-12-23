// Code and output, the way the code area shows them.
import { Fragment } from "react";
import type { CodeLine } from "../../api/ops.gen";
import { plural, t } from "../../text";

export function Snippet(p: { text: string; label: string }) {
  const lines = p.text.split("\n");
  // Taken from inside something, it need not keep how far in it was.
  const deep = Math.min(...lines.filter((l) => l.trim()).map((l) => l.search(/\S/)));
  const text = Number.isFinite(deep) ? lines.map((l) => l.slice(deep)).join("\n") : p.text;
  return (
    <pre className="snippet" data-wrap={lines.length < 3} dir="ltr" tabIndex={0} role="group" aria-label={p.label}>
      <code>{text}</code>
    </pre>
  );
}

/** Changed lines with their numbers on both sides. Lines left out between them are counted. */
export function ChangedLines(p: { lines: CodeLine[]; path: string }) {
  let last: CodeLine | undefined;
  return (
    <div className="code" style={{ "--digits": 3 } as React.CSSProperties} dir="ltr" tabIndex={0} role="group" aria-label={t("Changes in {path}", { path: p.path })}>
      {p.lines.map((l, i) => {
        const gap = last ? (l.after != null && last.after != null ? l.after - last.after - 1 : 0) : 0;
        if (l.after != null || !last) last = l;
        const kind = l.before == null ? "added" : l.after == null ? "removed" : undefined;
        return (
          <Fragment key={i}>
            {gap > 0 && <div className="code-gap">{plural(gap, { one: "{n} line that did not change", other: "{n} lines that did not change" })}</div>}
            <div className="code-line" data-change={kind}>
              <span className="code-number">{l.before}</span>
              <span className="code-number">{l.after}</span>
              <span className="code-sign">
                {kind === "added" ? "+" : kind === "removed" ? "−" : ""}
                {kind && <span className="unseen">{kind === "added" ? t("added") : t("removed")}</span>}
              </span>
              <code>{l.text}</code>
            </div>
          </Fragment>
        );
      })}
    </div>
  );
}
