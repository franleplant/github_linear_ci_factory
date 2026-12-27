// The code of a pull request: what is most worth reading first, and what programs wrote folded (PR-10).
import { Check, ChevronDown, Columns2, Rows2 } from "lucide-react";
import { Fragment, type ReactNode, useEffect, useMemo, useRef, useState } from "react";
import { Link, useLocation, useSearchParams } from "react-router";
import { useAct, useRead } from "../../api/client";
import type { Changed, KeptComment, Line, MovedLines, Ops, TouchedCode } from "../../api/ops.gen";
import { number, plural, t } from "../../text";
import { ChangedLines, type ChangedRange, Counts, Loaded, Menu, Notice, Reference, Repeated, StatusMark, Tag, setPrefs, useCommand, usePrefs } from "../../ui";
import { CommentOnLines, type Comments, StartComment, Suggestions, ThreadBox, useComments } from "./Comments";
import { KeptBox, useKeptComments } from "./Unsent";
import { sawCode } from "./Sitting";
import { judged } from "./Yours";
import { kinds, tabOf } from "./state";
import type { Detail } from "./types";

type Out = Ops["pulls.changes"]["output"];

/** Files opened without being asked, and the most lines one of them can have. */
const OPEN = 20;
const LONG = 1200;

/** `src/pay.rs:R10-R20`: lines 10 to 20 as they are now. `L` is for lines as they were. */
export function rangeOf(part: string): { path: string; here: ChangedRange } | undefined {
  const m = /^(.+):([LR])(\d+)(?:-[LR](\d+))?$/.exec(part);
  if (!m) return undefined;
  const [from, to] = [Number(m[3]), Number(m[4] ?? m[3])];
  return { path: m[1] ?? "", here: { side: m[2] === "L" ? "before" : "after", from: Math.min(from, to), to: Math.max(from, to) } };
}
export function partOf(path: string, r: ChangedRange): string {
  const s = r.side === "before" ? "L" : "R";
  return `${path}:${s}${r.from}-${s}${r.to}`;
}

function movesOf(moved: MovedLines[], file: Changed) {
  const old = file.moved_from ?? file.path;
  const to = moved.filter((m) => m.to === file.path);
  const from = moved.filter((m) => m.from === old);
  const at = (l: Line): { start: boolean; text: string } | undefined => {
    // Lines on both sides did not change, and so they did not move either.
    if ((l.before == null) === (l.after == null)) return undefined;
    if (l.after != null) {
      const m = to.find((m) => l.after != null && l.after >= m.to_line && l.after < m.to_line + m.lines);
      return m && { start: l.after === m.to_line, text: m.from === old ? t("Moved from line {n}", { n: m.from_line }) : t("Moved from {path}, line {n}", { path: m.from, n: m.from_line }) };
    }
    const m = from.find((m) => l.before != null && l.before >= m.from_line && l.before < m.from_line + m.lines);
    return m && { start: l.before === m.from_line, text: m.to === file.path ? t("Moved to line {n}", { n: m.to_line }) : t("Moved to {path}, line {n}", { path: m.to, n: m.to_line }) };
  };
  return at;
}

function Lines(p: { detail: Detail; file: Changed; since: number | undefined; moved: MovedLines[]; comments: Comments; kept: KeptComment[]; forReview: boolean }) {
  const { pull } = p.detail;
  const { split, ignoreSpace } = usePrefs();
  const read = useRead("pulls.diff", { pull: pull.id, path: p.file.path, ...(p.since ? { since: p.since } : {}), ...(ignoreSpace ? { ignore_space: true } : {}) });
  const { hash, search } = useLocation();
  const wanted = useMemo(() => rangeOf(decodeURIComponent(hash.slice(1))), [hash]);
  const start = wanted?.path === p.file.path ? wanted.here : undefined;
  const [here, setHere] = useState<ChangedRange | undefined>(start);
  const [writing, setWriting] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const from = start?.from;
  useEffect(() => {
    if (from !== undefined && read.data) box.current?.querySelector('[data-here="true"]')?.scrollIntoView({ block: "center" });
  }, [from, read.data !== undefined]);
  const wide = useWide();
  const at = movesOf(p.moved, p.file);
  const isCritical = (l: Line) =>
    p.file.critical.some((c) => {
      const n = c.gone ? l.before : l.after;
      return c.lines != null && n != null && n >= c.lines.from && n <= c.lines.to;
    });
  const texts = (r: ChangedRange, d: Ops["pulls.diff"]["output"]): string =>
    (d.parts ?? [])
      .flat()
      .filter((l) => {
        const n = l[r.side];
        return n != null && n >= r.from && n <= r.to;
      })
      .map((l) => l.text)
      .join("\n");
  const pick = (r: ChangedRange) => {
    setHere(r);
    setWriting(true);
    // The address names these lines, for whoever it is given to.
    history.replaceState(history.state, "", `${location.pathname}${search}#${encodeURIComponent(partOf(p.file.path, r))}`);
  };
  return (
    <Loaded read={read}>
      {(d) => {
        if (!d.parts) return <p className="nothing">{t("Not text, or too large to compare here.")}</p>;
        if (d.parts.length === 0)
          return <p className="nothing">{ignoreSpace ? t("Only spaces changed.") : p.file.moved_from ? t("Moved without changes.") : t("The lines are the same. Only whether it can be run changed.")}</p>;
        // As the file was, compared with an earlier version, is not what the lines were counted in.
        const fits = (c: KeptComment, l: Line) => c.on.head === pull.head && !(p.since && c.on.side === "before") && l[c.on.side] === c.on.to;
        const under = (l: Line): ReactNode => {
          const threads = p.comments.on(p.file.path, l);
          const kept = p.kept.filter((c) => fits(c, l));
          const last = writing && here && l[here.side] === here.to;
          if (threads.length + kept.length === 0 && !last) return undefined;
          return (
            <>
              {threads.map((x) => (
                <ThreadBox key={x.id} pull={pull} thread={x} comments={p.comments} />
              ))}
              {kept.map((c) => (
                <KeptBox key={c.id} pull={pull} comment={c} />
              ))}
              {last && <StartComment pull={pull} path={p.file.path} range={here} text={texts(here, d)} forReview={p.forReview} onDone={() => setWriting(false)} />}
            </>
          );
        };
        return (
          <div ref={box}>
            <ChangedLines
              parts={d.parts}
              path={p.file.path}
              split={split && wide}
              here={here}
              onHere={pick}
              moved={(l) => at(l) !== undefined}
              marked={isCritical}
              beside={(l) => {
                const m = at(l);
                return m?.start && <span className="moved-note">{m.text}</span>;
              }}
              under={under}
            />
            {d.cut && <p className="nothing">{t("There are more changed lines than can be shown here.")}</p>}
            {p.comments.elsewhere(p.file.path, d.parts).map((x) => (
              <ThreadBox key={x.id} pull={pull} thread={x} comments={p.comments} away />
            ))}
            {p.kept
              .filter((c) => !d.parts?.some((part) => part.some((l) => fits(c, l))))
              .map((c) => (
                <KeptBox key={c.id} pull={pull} comment={c} away />
              ))}
          </div>
        );
      }}
    </Loaded>
  );
}

/** Two versions side by side need room for both. */
function useWide(): boolean {
  const query = useMemo(() => matchMedia("(min-width: 900px)"), []);
  const [wide, setWide] = useState(query.matches);
  useEffect(() => {
    const change = () => setWide(query.matches);
    query.addEventListener("change", change);
    return () => query.removeEventListener("change", change);
  }, [query]);
  return wide;
}

/** Which critical code a file's changes touch, and why it is critical. */
function CriticalNotes(p: { critical: TouchedCode[] }) {
  if (p.critical.length === 0) return null;
  return (
    <ul className="critical-notes">
      {p.critical.map((c, i) => (
        <li key={i}>
          <StatusMark mark="warn" tone="wait">
            {c.symbol ? <span className="mono">{c.symbol}</span> : !c.lines ? t("All of this file") : c.lines.from === c.lines.to ? t("Line {n}", { n: c.lines.from }) : t("Lines {from} to {to}", c.lines)} {c.gone ? t("was critical and is gone:") : t("is critical:")} <span dir="auto">{c.reason}</span>
          </StatusMark>
        </li>
      ))}
    </ul>
  );
}

function OneFile(p: { detail: Detail; file: Changed; since: number | undefined; moved: MovedLines[]; comments: Comments; kept: KeptComment[]; forReview: boolean; first: boolean; viewed: boolean; onViewed: (yes: boolean) => void; repo: string | undefined }) {
  const { file, viewed } = p;
  const { hash } = useLocation();
  const wanted = decodeURIComponent(hash.slice(1));
  const asked = wanted === `file-${file.path}` || rangeOf(wanted)?.path === file.path;
  const [open, setOpen] = useState(asked || (p.first && !viewed && (file.lines_added ?? 0) + (file.lines_removed ?? 0) < LONG));
  useEffect(() => {
    if (asked) setOpen(true);
  }, [asked]);
  const said = p.comments.count(file.path);
  return (
    <details className="change" id={`file-${file.path}`} open={open} data-viewed={viewed} onToggle={(e) => setOpen(e.currentTarget.open)}>
      <summary>
        <span className="mono" dir="ltr">
          {file.moved_from && <span className="muted">{file.moved_from} → </span>}
          {file.path}
        </span>
        {!file.before && <Tag tone="good">{t("New")}</Tag>}
        {!file.after && <Tag tone="bad">{t("Deleted")}</Tag>}
        {file.moved_from && <Tag>{t("Moved")}</Tag>}
        {file.critical.length > 0 && <Tag tone="wait">{t("Critical")}</Tag>}
        {said > 0 && <Tag tone="active">{plural(said, { one: "{n} open comment", other: "{n} open comments" })}</Tag>}
        {p.kept.length > 0 && <Tag tone="wait">{t("{n} not sent yet", { n: p.kept.length })}</Tag>}
        <Counts added={file.lines_added} removed={file.lines_removed} />
      </summary>
      <CriticalNotes critical={file.critical} />
      <div className="change-tools">
        <label className="viewed">
          <input
            type="checkbox"
            checked={viewed}
            onChange={(e) => {
              p.onViewed(e.target.checked);
              setOpen(!e.target.checked);
            }}
          />
          {t("Viewed")}
        </label>
        {/* R opens the one of the file someone is at. */}
        {open && !p.since && (
          <Repeated value={true}>
            <CommentOnLines pull={p.detail.pull} path={file.path} deleted={!file.after} forReview={p.forReview} />
          </Repeated>
        )}
        {p.repo && file.after && (
          <Link className="muted small" to={`/code/${encodeURIComponent(p.repo)}/files/${file.path.split("/").map(encodeURIComponent).join("/")}?at=${p.detail.pull.head}`}>
            {t("Open the whole file")}
          </Link>
        )}
      </div>
      {open && <Lines detail={p.detail} file={file} since={p.since} moved={p.moved} comments={p.comments} kept={p.kept} forReview={p.forReview} />}
    </details>
  );
}

function Tools(p: { detail: Detail; me: string | undefined; since: number | undefined; viewed: number; of: number; onSince: (n: number | undefined) => void }) {
  const { pull: x, reviews } = p.detail;
  const { split, ignoreSpace, byPath } = usePrefs();
  const versions = useRead("pulls.versions", { pull: x.id }).data?.versions ?? [];
  const mine = [...reviews].reverse().find((r) => r.by.member === p.me && r.version < x.versions);
  useCommand({ id: "pull-split", name: split ? t("One version above the other") : t("Side by side"), run: () => setPrefs({ split: !split }) });
  const earlier = versions.filter((v) => v.number < x.versions);
  return (
    <div className="change-bar">
      {earlier.length > 0 && (
        <Menu
          label={t("Which changes")}
          button={
            <>
              {p.since ? t("Since version {n}", { n: p.since }) : t("All changes")} <ChevronDown aria-hidden="true" />
            </>
          }
          choices={[
            { name: t("All changes"), chosen: !p.since, run: () => p.onSince(undefined) },
            ...(mine ? [{ name: t("Since your review"), note: t("version {n}", { n: mine.version }), chosen: p.since === mine.version, run: () => p.onSince(mine.version) }] : []),
            ...[...earlier].reverse().map((v) => ({ name: t("Since version {n}", { n: v.number }), chosen: p.since === v.number, run: () => p.onSince(v.number) })),
          ]}
        />
      )}
      <Menu
        label={t("Order")}
        button={
          <>
            {byPath ? t("By path") : t("Most important first")} <ChevronDown aria-hidden="true" />
          </>
        }
        choices={[
          { name: t("Most important first"), chosen: !byPath, run: () => setPrefs({ byPath: false }) },
          { name: t("By path"), chosen: byPath, run: () => setPrefs({ byPath: true }) },
        ]}
      />
      <button type="button" className="button split-button" aria-pressed={split} onClick={() => setPrefs({ split: !split })}>
        {split ? <Columns2 aria-hidden="true" /> : <Rows2 aria-hidden="true" />}
        {t("Side by side")}
      </button>
      <button type="button" className="button" aria-pressed={ignoreSpace} onClick={() => setPrefs({ ignoreSpace: !ignoreSpace })}>
        {ignoreSpace && <Check aria-hidden="true" />}
        {t("Ignore spaces")}
      </button>
      <span className="progress">
        <progress value={p.viewed} max={Math.max(p.of, 1)} aria-label={t("Files you viewed")} />
        <span className="muted small tabular">{t("{n} of {all} viewed", { n: p.viewed, all: p.of })}</span>
      </span>
    </div>
  );
}

/** The file names that need their folder beside them to be told apart. */
function twiceIn(paths: string[]): Set<string> {
  const names = paths.map((p) => p.slice(p.lastIndexOf("/") + 1));
  return new Set(names.filter((n, i) => names.indexOf(n) !== i));
}

/** Under the title and tabs of the page, which stay in view. */
const BELOW_TITLE = 170;
/** Goes through the files with J and K, marks the one someone is at with V, and comments on it with R. */
function useFileKeys(comments: boolean) {
  const box = useRef<HTMLDivElement>(null);
  const all = () => [...(box.current?.querySelectorAll<HTMLDetailsElement>("details.change") ?? [])].filter((x) => x.checkVisibility());
  /** Where the focus is, or else what is at the top. */
  const at = (files: HTMLDetailsElement[]): number => {
    const focus = files.findIndex((x) => x.contains(document.activeElement));
    return focus >= 0 ? focus : files.findLastIndex((x) => x.getBoundingClientRect().top <= BELOW_TITLE);
  };
  const move = (by: number) => {
    const files = all();
    const next = files[Math.max(0, at(files) + by)];
    if (!next) return;
    next.querySelector("summary")?.focus({ preventScroll: true });
    next.scrollIntoView({ block: "start" });
  };
  const here = () => {
    const files = all();
    return files[Math.max(0, at(files))];
  };
  useCommand({ id: "file-next", name: t("Next file"), keys: "j", run: () => move(1) });
  useCommand({ id: "file-before", name: t("Previous file"), keys: "k", run: () => move(-1) });
  useCommand({
    id: "file-viewed",
    name: t("Mark file as viewed, and go on"),
    keys: "v",
    run: () => {
      const file = here();
      const mark = file?.querySelector<HTMLInputElement>(".viewed input");
      if (!file || !mark) return;
      const done = !mark.checked;
      file.querySelector("summary")?.focus({ preventScroll: true });
      mark.click();
      // Once it is folded, the next one is where it will be.
      if (done) requestAnimationFrame(() => move(1));
    },
  });
  useCommand(
    comments
      ? {
          id: "file-comment",
          name: t("Comment on lines"),
          keys: "r",
          run: () => {
            const file = here();
            if (!file) return;
            file.open = true;
            requestAnimationFrame(() => file.querySelector<HTMLElement>('.change-tools [aria-haspopup="dialog"]')?.click());
          },
        }
      : null,
  );
  return box;
}

function Files(p: { detail: Detail; me: string | undefined; out: Out; since: number | undefined; tools: (viewed: number, of: number) => ReactNode }) {
  const { files, total, moved, mixed } = p.out;
  const pull = p.detail.pull;
  const { byPath } = usePrefs();
  const { head } = p.out;
  useEffect(() => {
    if (!p.since) sawCode(pull.id, head);
  }, [pull.id, head, p.since]);
  const comments = useComments(pull, p.since);
  const kept = useKeptComments(pull.id);
  const forReview = pull.state === "open" && p.me !== undefined && pull.author.member !== p.me && !judged(p.detail, p.me);
  const marks = useRead("pulls.viewed", { pull: pull.id }).data?.files ?? [];
  const mark = useAct("pulls.mark_viewed");
  const repo = useRead("code.repository", { repo: pull.repo }).data?.name;
  // What was pressed shows at once, before the server has answered.
  const [pressed, setPressed] = useState<Record<string, boolean>>({});
  const isViewed = (f: Changed) => pressed[f.path] ?? marks.some((m) => m.path === f.path && (m.id ?? null) === (f.id_after ?? null));
  // Critical code is always shown, whoever wrote it.
  const written = files.filter((f) => f.kind === "generated" && f.critical.length === 0);
  const own = files.filter((f) => !written.includes(f));
  const groupOf = (f: Changed) => (f.critical.length > 0 ? t("Critical code") : kinds[f.kind]);
  const many = own.some((f) => groupOf(f) !== kinds.code);
  const shown = byPath ? [...own].sort((a, b) => (a.path < b.path ? -1 : 1)) : own;
  const viewed = own.filter(isViewed).length;
  const sum = (k: "lines_added" | "lines_removed") => files.reduce((n, f) => n + (f[k] ?? 0), 0);
  let above: string | undefined;
  const one = (f: Changed, first: boolean) => (
    <OneFile
      key={f.path}
      detail={p.detail}
      file={f}
      since={p.since}
      moved={moved}
      comments={comments}
      kept={kept.filter((c) => c.on.path === f.path)}
      forReview={forReview}
      first={first}
      viewed={isViewed(f)}
      repo={repo}
      onViewed={(yes) => {
        setPressed({ ...pressed, [f.path]: yes });
        mark.mutate({ pull: pull.id, path: f.path, id: f.id_after ?? null, viewed: yes }, { onSettled: () => setPressed(({ [f.path]: _, ...rest }) => rest) });
      }}
    />
  );
  const box = useFileKeys(!p.since);
  const twice = twiceIn(files.map((f) => f.path));
  const line = (f: Changed) => {
    const [folder, name] = [f.path.slice(0, f.path.lastIndexOf("/") + 1), f.path.slice(f.path.lastIndexOf("/") + 1)];
    return (
        <li key={f.path} data-viewed={isViewed(f)}>
          <a href={`#${encodeURIComponent(`file-${f.path}`)}`}>
            <span className="mono" dir="ltr" title={f.path}>
              {name}
              {twice.has(name) && <span className="change-folder">{folder}</span>}
            </span>
            {isViewed(f) && <Check aria-label={t("Viewed")} />}
            {comments.count(f.path) > 0 && <span className="count">{comments.count(f.path)}</span>}
            <span className="change-size">{number((f.lines_added ?? 0) + (f.lines_removed ?? 0))}</span>
          </a>
        </li>
    );
  };
  // Under the same headings as the files themselves.
  const groups = new Map<string, Changed[]>();
  for (const f of shown) {
    const group = byPath || !many ? "" : groupOf(f);
    groups.set(group, [...(groups.get(group) ?? []), f]);
  }
  if (written.length > 0) groups.set(t("Written by programs"), written);
  const list = [...groups].map(([group, of]) => (
    <Fragment key={group}>
      {group && <h2>{group}</h2>}
      <ul>{of.map(line)}</ul>
    </Fragment>
  ));
  return (
    <div className="change-page">
      {files.length > 1 && (
        <nav className="change-list" aria-label={t("Changed files")}>
          {list}
        </nav>
      )}
      <div className="changes" ref={box}>
        {p.tools(viewed, own.length)}
        <p className="muted small">
          {plural(total, { one: "{n} file", other: "{n} files" })}
          {written.length > 0 && plural(written.length, { one: ", {n} of them written by a program", other: ", {n} of them written by programs" })} <Counts added={sum("lines_added")} removed={sum("lines_removed")} />
        </p>
        {/* Where there is no room for the list at the side. */}
        {files.length > 1 && (
          <details className="change-jump">
            <summary>{t("Go to a file")}</summary>
            {list}
          </details>
        )}
        {mixed.length > 0 && (
          <Notice title={t("Some of this may not be the author's")}>
            <p>{t("The target branch changed the same lines meanwhile, so what came from there cannot be told apart in: {files}", { files: mixed.join(", ") })}</p>
          </Notice>
        )}
        <Suggestions pull={pull} comments={comments} />
        {shown.map((f, i) => {
          const group = groupOf(f);
          const head = !byPath && many && group !== above;
          above = group;
          return (
            <div key={f.path} className="change-group">
              {head && <h2>{group}</h2>}
              {one(f, i < OPEN)}
            </div>
          );
        })}
        {written.length > 0 && (
          <details className="written">
            <summary>
              {plural(written.length, { one: "{n} file written by a program", other: "{n} files written by programs" })}{" "}
              <Counts added={written.reduce((n, f) => n + (f.lines_added ?? 0), 0)} removed={written.reduce((n, f) => n + (f.lines_removed ?? 0), 0)} />
            </summary>
            {written.map((f) => one(f, false))}
          </details>
        )}
        {total > files.length && <p className="muted">{plural(total - files.length, { one: "{n} more file changed and is not listed.", other: "{n} more files changed and are not listed." })}</p>}
      </div>
    </div>
  );
}

export function Changes(p: { detail: Detail; me: string | undefined }) {
  const [query, setQuery] = useSearchParams();
  const pull = p.detail.pull;
  const asked = Number(query.get("since"));
  const since = asked > 0 && asked < pull.versions ? asked : undefined;
  const read = useRead("pulls.changes", { pull: pull.id, ...(since ? { since } : {}) });
  const below = useRead("pulls.stack", { pull: pull.id }).data?.layers.find((l) => l.pull === pull.id)?.on;
  const tools = (viewed: number, of: number) => <Tools detail={p.detail} me={p.me} since={since} viewed={viewed} of={of} onSince={(n) => setQuery(n ? { since: String(n) } : {})} />;
  return (
    <>
      {below != null && (
        <p className="muted">
          {t("Only what this one adds. It builds on")} <Reference subject={`pull:${below}`} />
        </p>
      )}
      <Loaded
        read={read}
        empty={(c) =>
          c.total === 0 && (
            <>
              {since && tools(0, 0)}
              <Notice title={t("No files differ")}>
                {since ? (
                  <Link className="button" to={tabOf(pull.id, "code")}>
                    {t("Show all changes")}
                  </Link>
                ) : (
                  <p>{t("{branch} already has all of this.", { branch: pull.into })}</p>
                )}
              </Notice>
            </>
          )
        }
      >
        {(out) => <Files key={since ?? 0} detail={p.detail} me={p.me} out={out} since={since} tools={tools} />}
      </Loaded>
    </>
  );
}
