// Code on screen, the same wherever it appears: files, changes, and blocks in text.
import { Fragment, memo, type MouseEvent, type ReactNode, useEffect, useId, useMemo, useRef, useState } from "react";
import type { Line } from "../api/ops.gen";
import { plural, t } from "../text";
import { type Colored, useColors } from "./highlight";

const Text = memo(function Text(p: { text: string; colors: Colored | undefined }) {
  return <code>{p.colors ? p.colors.map((c, i) => <span key={i} style={c.color ? { color: c.color } : undefined}>{c.content}</span>) : p.text}</code>;
});

/** Lines that are next to each other on screen, from the first to the last. */
export type LineRange = { from: number; to: number };
export const rangeIn = (hash: string): LineRange | undefined => {
  const m = /^#L(\d+)(?:-L(\d+))?$/.exec(hash);
  if (!m) return undefined;
  const [a, b] = [Number(m[1]), Number(m[2] ?? m[1])];
  return { from: Math.min(a, b), to: Math.max(a, b) };
};
export const rangeHash = (r: LineRange): string => (r.from === r.to ? `#L${r.from}` : `#L${r.from}-L${r.to}`);

const TOGETHER = 200;
const none: LineRange[] = [];
type Beside = (line: number) => ReactNode;

const Block = memo(function Block(p: { first: number; lines: string[]; colors: Colored[]; from: number; to: number; marked: LineRange[]; beside: Beside | undefined; onPick: ((line: number, further: boolean) => void) | undefined }) {
  const pick = (n: number) => (e: MouseEvent) => {
    e.preventDefault();
    p.onPick?.(n, e.shiftKey);
  };
  return (
    <div className="code-block" style={{ containIntrinsicBlockSize: `auto ${p.lines.length * 20}px` }}>
      {p.lines.map((text, i) => {
        const n = p.first + i;
        return (
          <div key={n} id={`L${n}`} className="code-line" data-here={n >= p.from && n <= p.to} data-marked={p.marked.some((r) => n >= r.from && n <= r.to) || undefined}>
            {p.beside && <span className="code-beside">{p.beside(n)}</span>}
            {/* Thousands of stops for the Tab key would be in the way. "Go to line" does it from the keyboard. */}
            <a className="code-number" href={`#L${n}`} tabIndex={-1} onClick={pick(n)}>
              {n}
            </a>
            <Text text={text} colors={p.colors[i]} />
          </div>
        );
      })}
    </div>
  );
});

/** The name in the code under the pointer. */
function nameAt(e: MouseEvent): string | undefined {
  const line = (e.target as Element).closest(".code-line > code");
  const at = line && document.caretPositionFromPoint?.(e.clientX, e.clientY);
  if (!line || !at || !line.contains(at.offsetNode)) return undefined;
  const before = document.createRange();
  before.setStart(line, 0);
  before.setEnd(at.offsetNode, at.offset);
  const text = line.textContent ?? "";
  const n = before.toString().length;
  const start = /[\p{L}\p{N}_$]*$/u.exec(text.slice(0, n))?.[0] ?? "";
  const name = start + (/^[\p{L}\p{N}_$]*/u.exec(text.slice(n))?.[0] ?? "");
  return /^[\p{L}_$]/u.test(name) ? name : undefined;
}

/**
 * The text of a file, with line numbers. Picking a number marks the line, and picking another with
 * Shift marks all between. `beside` puts something before each line, and
 * `marked` lines have a line beside them. `onName` hears of names in the code that are clicked.
 */
export function Code(p: { text: string; path: string; here?: LineRange | undefined; onHere?: (r: LineRange) => void; beside?: Beside; marked?: LineRange[] | undefined; onName?: (name: string) => void }) {
  const lines = useMemo(() => (p.text.endsWith("\n") ? p.text.slice(0, -1) : p.text).split("\n"), [p.text]);
  const colors = useColors(p.text, p.path);
  const ref = useRef<HTMLDivElement>(null);
  const { from, to } = p.here ?? { from: 0, to: -1 };
  const latest = useRef(p);
  latest.current = p;
  const pick = useMemo(
    () => (n: number, further: boolean) => {
      const { here, onHere } = latest.current;
      onHere?.(further && here ? { from: Math.min(here.from, n), to: Math.max(here.to, n) } : { from: n, to: n });
    },
    [],
  );
  useEffect(() => {
    const line = from > 0 && ref.current?.querySelector(`#L${from}`);
    if (!line) return;
    const { top, bottom } = line.getBoundingClientRect();
    if (top < 60 || bottom > innerHeight) line.scrollIntoView({ block: "center" });
  }, [from, p.path]);
  const blocks: ReactNode[] = [];
  for (let at = 0; at < lines.length; at += TOGETHER) {
    const [first, last] = [at + 1, at + TOGETHER];
    const touched = from <= last && to >= first;
    blocks.push(
      <Block
        key={at}
        first={first}
        lines={lines.slice(at, last)}
        colors={colors.slice(at, last)}
        from={touched ? from : 0}
        to={touched ? to : -1}
        marked={p.marked ?? none}
        beside={p.beside}
        onPick={p.onHere && pick}
      />,
    );
  }
  // Selecting text is no click, and what follows a click on a name should be possible to undo by going on reading.
  const click = (e: MouseEvent) => {
    const name = p.onName && getSelection()?.isCollapsed && nameAt(e);
    if (name) p.onName?.(name);
  };
  return (
    <div className="code" onClick={click} data-names={p.onName ? true : undefined} dir="ltr" ref={ref} tabIndex={0} role="region" aria-label={t("Text of {path}", { path: p.path })} style={{ "--digits": String(lines.length).length } as React.CSSProperties}>
      {blocks}
    </div>
  );
}

/** A few lines of code in the middle of text. */
export function CodeSnippet(p: { text: string; language: string }) {
  const text = p.text.replace(/\n$/, "");
  const colors = useColors(text, p.language);
  return (
    // Wide code scrolls, and what scrolls has to be reachable from the keyboard.
    <pre dir="ltr" tabIndex={0}>
      {text.split("\n").map((line, i) => (
        <Fragment key={i}>
          {i > 0 && "\n"}
          <Text text={line} colors={colors[i]} />
        </Fragment>
      ))}
    </pre>
  );
}

/** Lines on one side of a comparison. */
export type ChangedRange = LineRange & { side: "before" | "after" };
type Around = {
  /** Something above a group of lines, such as why it was picked. */
  above?: (lines: Line[], index: number) => ReactNode;
  /** Something at the end of a line, such as the evidence that covers it. */
  beside?: (line: Line) => ReactNode;
  /** Something under a line, such as comments on it. */
  under?: (line: Line) => ReactNode;
  /** Whether a changed line only came from, or went to, somewhere else. */
  moved?: (line: Line) => boolean;
  /** Whether a line is in code that is marked as critical. */
  marked?: (line: Line) => boolean;
  /** Both versions next to each other, and not one above the other. */
  split?: boolean;
  /** Marked lines. Without `onHere`, lines cannot be marked. */
  here?: ChangedRange | undefined;
  onHere?: (r: ChangedRange) => void;
};

type Shown = { line: Line; colors: Colored | undefined };
/** What is on each side of a row. A removed line is beside the one that was put in its place. */
function pairs(lines: Shown[]): { before?: Shown; after?: Shown }[] {
  const out: { before?: Shown; after?: Shown }[] = [];
  let open = 0;
  for (const x of lines) {
    if (x.line.before != null && x.line.after != null) {
      out.push({ before: x, after: x });
      open = out.length;
    } else if (x.line.after == null) out.push({ before: x });
    else {
      while (open < out.length && out[open]?.after) open++;
      const row = out[open];
      if (row) row.after = x;
      else out.push({ after: x });
    }
  }
  return out;
}

function Part(p: Around & { lines: Line[]; path: string }) {
  const { was, now } = useMemo(
    () => ({
      was: p.lines.filter((l) => l.before != null).map((l) => l.text).join("\n"),
      now: p.lines.filter((l) => l.after != null).map((l) => l.text).join("\n"),
    }),
    [p.lines],
  );
  const old = useColors(was, p.path);
  const fresh = useColors(now, p.path);
  let [a, b] = [0, 0];
  const lines = p.lines.map((line): Shown => {
    const colors = line.after == null ? old[a] : fresh[b];
    if (line.before != null) a++;
    if (line.after != null) b++;
    return { line, colors };
  });
  const number = (l: Line, side: "before" | "after") => {
    const n = l[side];
    if (n == null || !p.onHere) return <span className="code-number">{n}</span>;
    const pick = (e: MouseEvent) => {
      const h = p.here?.side === side && e.shiftKey ? p.here : { from: n, to: n };
      p.onHere?.({ side, from: Math.min(h.from, n), to: Math.max(h.to, n) });
    };
    return (
      <button type="button" className="code-number" tabIndex={-1} aria-label={t("Line {n}", { n })} onClick={pick}>
        {n}
      </button>
    );
  };
  const about = (l: Line) => {
    const at = p.here && l[p.here.side];
    return {
      "data-change": l.before == null ? "added" : l.after == null ? "removed" : undefined,
      "data-moved": p.moved?.(l) || undefined,
      "data-marked": p.marked?.(l) || undefined,
      "data-here": p.here && at != null && at >= p.here.from && at <= p.here.to,
    };
  };
  const sign = (l: Line) => (
    <span className="code-sign">
      {l.before == null ? "+" : l.after == null ? "−" : ""}
      {l.before == null ? <span className="unseen">{t("added")}</span> : l.after == null && <span className="unseen">{t("removed")}</span>}
    </span>
  );
  const under = (x: ReactNode) => x && <div className="code-under">{x}</div>;
  if (!p.split)
    return lines.map(({ line, colors }, i) => (
      <Fragment key={i}>
        <div className="code-line" {...about(line)}>
          {number(line, "before")}
          {number(line, "after")}
          {sign(line)}
          <Text text={line.text} colors={colors} />
          {p.beside?.(line)}
        </div>
        {under(p.under?.(line))}
      </Fragment>
    ));
  return pairs(lines).map(({ before, after }, i) => (
    <Fragment key={i}>
      <div className="code-pair">
        {(["before", "after"] as const).map((side) => {
          const x = side === "before" ? before : after;
          if (!x) return <div key={side} className="code-line" data-none="true" />;
          return (
            <div key={side} className="code-line" {...about(x.line)}>
              {number(x.line, side)}
              {before === after ? <span className="code-sign" /> : sign(x.line)}
              <Text text={x.line.text} colors={x.colors} />
              {(side === "after" || before !== after) && p.beside?.(x.line)}
            </div>
          );
        })}
      </div>
      {before !== after && before && under(p.under?.(before.line))}
      {after && under(p.under?.(after.line))}
    </Fragment>
  ));
}

/** Lines that changed, in groups with some around them. `pull` where several stand on one page, which may change the same file. */
export function ChangedLines(p: Around & { parts: Line[][]; path: string; pull?: number }) {
  const name = p.pull ? t("Changes in {path}, pull request {n}", { path: p.path, n: String(p.pull) }) : t("Changes in {path}", { path: p.path });
  let last = 0;
  const most = Math.max(...p.parts.flatMap((x) => x.slice(-1)).map((l) => Math.max(l.before ?? 0, l.after ?? 0)), 1);
  return (
    <div className="code" data-split={p.split} dir="ltr" tabIndex={0} role="region" aria-label={name} style={{ "--digits": String(most).length } as React.CSSProperties}>
      {p.parts.map((lines, i) => {
        const first = lines.find((l) => l.after != null)?.after ?? 1;
        const skipped = first - last - 1;
        last = lines.findLast((l) => l.after != null)?.after ?? last;
        return (
          <Fragment key={i}>
            {skipped > 0 && <div className="code-gap">{plural(skipped, { one: "{n} line that did not change", other: "{n} lines that did not change" })}</div>}
            {p.above?.(lines, i)}
            <Part {...p} lines={lines} />
          </Fragment>
        );
      })}
    </div>
  );
}

/** How many lines were added and removed. */
export function Counts(p: { added: number | null | undefined; removed: number | null | undefined }) {
  if (p.added == null || p.removed == null) return null;
  return (
    <span className="counts tabular">
      <span className="added">
        +{p.added}
        <span className="unseen"> {t("lines added")}</span>
      </span>
      <span className="removed">
        −{p.removed}
        <span className="unseen"> {t("lines removed")}</span>
      </span>
    </span>
  );
}

const isDark = (): boolean => getComputedStyle(document.documentElement).colorScheme === "dark" || (!document.documentElement.dataset.theme && matchMedia("(prefers-color-scheme: dark)").matches);

/** A diagram written as text, in the Mermaid language. Shows the text if it cannot be drawn. */
export function Diagram(p: { text: string }) {
  const id = `d${useId().replace(/\W/g, "")}`;
  const [svg, setSvg] = useState<string>();
  useEffect(() => {
    let stopped = false;
    void (async () => {
      const { default: mermaid } = await import("mermaid");
      // Strict: nothing in the text becomes HTML, a script or a link that acts.
      mermaid.initialize({ startOnLoad: false, securityLevel: "strict", theme: isDark() ? "dark" : "neutral", fontFamily: getComputedStyle(document.body).fontFamily });
      const drawn = await mermaid.render(id, p.text);
      // The figure around it has the name. Inside there is nothing for a screen reader to visit.
      if (!stopped) setSvg(drawn.svg.replace("<svg ", "<svg aria-hidden=\"true\" ").replace(/ role="[^"]*"/, ""));
    })().catch(() => {
      document.getElementById(`d${id}`)?.remove();
      if (!stopped) setSvg(undefined);
    });
    return () => {
      stopped = true;
    };
  }, [p.text, id]);
  return svg ? (
    <figure className="diagram" role="img" dir="auto" aria-label={t("Diagram: {text}", { text: p.text })} dangerouslySetInnerHTML={{ __html: svg }} />
  ) : (
    <CodeSnippet text={p.text} language="mermaid" />
  );
}
