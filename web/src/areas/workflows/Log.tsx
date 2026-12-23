// What a step wrote, live while it runs (CI-6).
import { ArrowDownToLine, ChevronRight, Search } from "lucide-react";
import { type ReactNode, useCallback, useEffect, useRef, useState } from "react";
import { useLocation } from "react-router";
import { Refused, call } from "../../api/client";
import { plural, t } from "../../text";
import { RefusalText, copyLink } from "../../ui";
import { type Line, type Part, fold, pieces } from "./lines";

type Which = { run: string; at: number; item: number; attempt: number };
const PAGE = 500;
/** How often a step that is running is asked for more. */
const EVERY = 800;

/** The part of the address that names a line, such as `log-2-0-153`. */
export const lineAddress = (w: Pick<Which, "at" | "item">, n: number): string => `log-${w.at}-${w.item}-${n}`;

type Known = { lines: Line[]; total: number; next: number | null; error: number | null; cut: boolean };

function useLog(which: Which, live: boolean, failed: boolean, aim: number | undefined) {
  const [known, setKnown] = useState<Known>();
  const [problem, setProblem] = useState<Refused | null>(null);
  const { run, at, item, attempt } = which;
  const get = useCallback(
    (input: { from?: number; at_error?: boolean; limit?: number }) => call("runs.log", { run, at, item, attempt, limit: PAGE, ...input }),
    [run, at, item, attempt],
  );
  const later = known?.next;
  // Begins where the reader most likely wants to look: the line in the address, the first error of
  // a step that failed, or the end of one that is still running.
  useEffect(() => {
    let here = true;
    const begin = async () => {
      let from = aim ? Math.max(1, aim - 12) : 1;
      if (!aim && live) from = Math.max(1, (await get({ limit: 1 })).total - 100);
      const log = await get(!aim && failed ? { at_error: true } : { from });
      if (here) setKnown({ lines: log.lines, total: log.total, next: log.next ?? null, error: log.first_error ?? null, cut: log.cut });
    };
    begin().catch((e) => here && e instanceof Refused && setProblem(e));
    return () => {
      here = false;
    };
    // Only for another step or attempt. While it is open, it grows and does not start again.
  }, [get, aim]);
  const onward = useCallback(async () => {
    if (!later) return;
    const log = await get({ from: later });
    setProblem(null);
    setKnown((k) => (k?.next === later ? { lines: [...k.lines, ...log.lines], total: log.total, next: log.next ?? null, error: log.first_error ?? null, cut: log.cut } : k));
  }, [get, later]);
  const back = async () => {
    const first = known?.lines[0]?.n ?? 1;
    const from = Math.max(1, first - PAGE);
    const log = await get({ from, limit: first - from });
    setKnown((k) => k && { ...k, lines: [...log.lines, ...k.lines] });
  };
  // More of a finished log is read when asked for. Of a running one, all that comes.
  const waiting = later !== null && later !== undefined && later > (known?.total ?? 0);
  useEffect(() => {
    if (!later || !waiting) return;
    let here = true;
    const again = async () => {
      if (!here) return;
      await onward().catch((e) => here && e instanceof Refused && setProblem(e));
      if (here) timer = setTimeout(again, EVERY);
    };
    let timer = setTimeout(again, live ? EVERY : 0);
    return () => {
      here = false;
      clearTimeout(timer);
    };
  }, [later, waiting, live, onward]);
  return { known, problem, onward, back, waiting };
}

function One(p: { which: Which; line: Line; aim: number | undefined }) {
  const { n, text, error } = p.line;
  const address = lineAddress(p.which, n);
  return (
    <div className="log-line" id={address} data-error={error} data-here={n === p.aim}>
      <button type="button" className="log-number" aria-label={t("Copy link to line {n}", { n })} onClick={() => void copyLink(`run:${p.which.run}`, address)}>
        {n}
      </button>
      <span className="log-text">
        {pieces(text).map((x, i) => (
          <span key={i} className={x.look || undefined}>
            {x.text}
          </span>
        ))}
      </span>
    </div>
  );
}

function Folded(p: { part: Exclude<Part, { line: Line }>; children: ReactNode }) {
  const { part } = p;
  return (
    <details className="log-part" open={part.open}>
      <summary>
        <ChevronRight aria-hidden="true" className="flip" />
        <span className="log-text">{part.title}</span>
        <span className="muted">{plural(part.lines.length, { one: "{n} line", other: "{n} lines" })}</span>
      </summary>
      {p.children}
    </details>
  );
}

function Found(p: { which: Which; words: string }) {
  const [found, setFound] = useState<Line[]>();
  useEffect(() => {
    let here = true;
    const timer = setTimeout(async () => {
      const { run, at, item, attempt } = p.which;
      const log = await call("runs.log", { run, at, item, attempt, search: p.words, limit: PAGE }).catch(() => undefined);
      if (here && log) setFound(log.lines);
    }, 150);
    return () => {
      here = false;
      clearTimeout(timer);
    };
  }, [p.which.run, p.which.at, p.which.item, p.which.attempt, p.words]);
  if (!found) return null;
  if (found.length === 0) return <p className="log-note">{t("No line has this text.")}</p>;
  return (
    <>
      <p className="log-note" role="status">
        {found.length === PAGE ? t("The first {n} lines with this text", { n: PAGE }) : plural(found.length, { one: "{n} line with this text", other: "{n} lines with this text" })}
      </p>
      {found.map((l) => (
        <One key={l.n} which={p.which} line={l} aim={undefined} />
      ))}
    </>
  );
}

export function Log(p: Which & { live: boolean; failed: boolean; label: string }) {
  const { hash } = useLocation();
  const which = { run: p.run, at: p.at, item: p.item, attempt: p.attempt };
  const start = `#${lineAddress(p, 0).slice(0, -1)}`;
  const aim = hash.startsWith(start) ? Number(hash.slice(start.length)) || undefined : undefined;
  const { known, problem, onward, back, waiting } = useLog(which, p.live, p.failed, aim);
  const [words, setWords] = useState("");
  const box = useRef<HTMLDivElement>(null);
  const [follows, setFollows] = useState(p.live && !aim);
  const count = known?.lines.length ?? 0;
  useEffect(() => {
    if (follows && box.current) box.current.scrollTop = box.current.scrollHeight;
  }, [count, follows]);
  useEffect(() => {
    if (aim && count) document.getElementById(lineAddress(p, aim))?.scrollIntoView({ block: "center" });
  }, [aim, count > 0]);
  if (problem && !known) return <RefusalText error={problem} />;
  if (!known) return <div className="log" data-state="loading" />;
  const first = known.lines[0]?.n ?? 1;
  const line = (l: Line) => <One key={l.n} which={which} line={l} aim={aim} />;
  return (
    <div className="log-frame">
      <div className="log-tools">
        <label className="log-search">
          <Search aria-hidden="true" />
          <input type="search" aria-label={t("Search this log")} placeholder={t("Search this log")} value={words} onChange={(e) => setWords(e.target.value)} />
        </label>
        <span className="muted small tabular">{plural(known.total, { one: "{n} line", other: "{n} lines" })}</span>
        {p.live && !follows && (
          <button type="button" className="button quiet" onClick={() => setFollows(true)}>
            <ArrowDownToLine aria-hidden="true" />
            {t("Follow the end")}
          </button>
        )}
      </div>
      {/* biome-ignore lint/a11y/noNoninteractiveTabindex: what scrolls has to be reached from the keyboard. */}
      <section
        className="log"
        aria-label={p.label}
        ref={box}
        tabIndex={0}
        onScroll={(e) => {
          const b = e.currentTarget;
          if (p.live) setFollows(b.scrollHeight - b.scrollTop - b.clientHeight < 24);
        }}
      >
        {words.trim() ? (
          <Found which={which} words={words.trim()} />
        ) : (
          <>
            {first > 1 && known.lines.length > 0 && (
              <button type="button" className="log-more" onClick={() => void back()}>
                {plural(first - 1, { one: "Show the line before this", other: "Show earlier lines, {n} in all" })}
              </button>
            )}
            {known.lines.length === 0 && <p className="log-note">{p.live || waiting ? t("Nothing written yet") : t("It wrote nothing.")}</p>}
            {fold(known.lines, aim).map((part) =>
              "line" in part ? (
                line(part.line)
              ) : (
                <Folded key={part.from} part={part}>
                  {part.lines.map(line)}
                </Folded>
              ),
            )}
            {known.next && !waiting && (
              <button type="button" className="log-more" onClick={() => void onward()}>
                {t("Show more")}
              </button>
            )}
          </>
        )}
      </section>
    </div>
  );
}
