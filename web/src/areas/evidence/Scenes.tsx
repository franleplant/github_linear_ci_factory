import { Link2, Pause, Play, RotateCcw } from "lucide-react";
import { type ReactNode, useEffect, useMemo, useRef, useState } from "react";
import { Link, useLocation } from "react-router";
import { fileUrl } from "../../api/client";
import type { BeforeAfter, CapturedSide, CheckShown } from "../../api/ops.gen";
import { number, plural, t } from "../../text";
import { Tag, Time, copyLink } from "../../ui";
import { compare } from "./compare";
import { ChangedLines, Snippet } from "./lines";
import { type Region, regions } from "./picture";
import { type Stretch, momentOf, place, together, total } from "./step";
import { moment } from "./words";

const SPEEDS = [0.5, 1, 1.5, 2];
type SideName = "before" | "after";
const sides: SideName[] = ["before", "after"];
const nameOf = (s: SideName) => (s === "before" ? t("Before") : t("After"));

/** Which recording and which commit one side shows. */
function Of(p: { side: SideName; capture: CapturedSide | null | undefined; alone?: boolean }) {
  const c = p.capture;
  return (
    <div className="side-name">
      {!p.alone && <strong>{nameOf(p.side)}</strong>}
      {c && (
        <Link className="mono muted" to={`/evidence/e/${c.evidence}`}>
          {c.commit.slice(0, 7)}
        </Link>
      )}
      {c && !c.current && <Tag tone="wait">{t("Out of date")}</Tag>}
      {c?.reported && <Tag>{t("Reported")}</Tag>}
      {!c && <span className="muted">{t("Nothing was captured")}</span>}
    </div>
  );
}

const spoken = (c: CapturedSide | null | undefined, at: number): string => c?.recording.captions?.findLast((x) => x.at <= at + 300)?.text ?? "";

/**
 * Two recordings of the same steps, side by side. They are kept in step by the captions they share:
 * the one that is done with a step sooner waits for the other. Also shows one alone.
 */
function Film(p: { scene: BeforeAfter; subject: string }) {
  const shown = sides.filter((s) => p.scene[s]);
  const videos = useRef<Partial<Record<SideName, HTMLVideoElement | null>>>({});
  const [found, setFound] = useState<Partial<Record<SideName, number>>>({});
  const [broken, setBroken] = useState<Partial<Record<SideName, boolean>>>({});
  const [playing, setPlaying] = useState(false);
  const [speed, setSpeed] = useState(1);
  const lengthOf = (s: SideName) => p.scene[s]?.recording.length ?? found[s] ?? 0;
  const [one, other] = [lengthOf("before"), lengthOf("after")];
  const stretches: Stretch[] = useMemo(
    () => together(p.scene.before?.recording, p.scene.after?.recording, { before: one, after: other }),
    [p.scene.before, p.scene.after, one, other],
  );
  const end = total(stretches);
  // An address can name a moment: `#play:NAME@12.5`.
  const hash = decodeURIComponent(useLocation().hash.slice(1));
  const part = `play:${p.scene.name}`;
  const asked = hash.startsWith(`${part}@`) ? Number(hash.slice(part.length + 1)) * 1000 : undefined;
  const [at, setAt] = useState(asked ?? 0);
  const here = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (asked === undefined || !(asked >= 0)) return;
    setAt(asked);
    here.current?.scrollIntoView({ block: "center" });
  }, [asked]);

  const now = useRef(at);
  now.current = at;
  const sought = useRef<Partial<Record<SideName, number>>>({});
  const seek = (s: SideName, v: HTMLVideoElement, to: number) => {
    sought.current[s] = to;
    v.currentTime = to / 1000;
  };
  useEffect(() => {
    if (!playing) return;
    let last = performance.now();
    let frame = requestAnimationFrame(function step(time) {
      // A video that is still loading holds the other one too.
      const ready = shown.every((s) => broken[s] || (videos.current[s]?.readyState ?? 0) >= 2);
      const next = Math.min(end, now.current + (ready ? (time - last) * speed : 0));
      last = time;
      setAt(next);
      if (next >= end) setPlaying(false);
      else frame = requestAnimationFrame(step);
    });
    return () => cancelAnimationFrame(frame);
  }, [playing, speed, end, broken]);
  useEffect(() => {
    for (const s of shown) {
      const v = videos.current[s];
      if (!v || broken[s]) continue;
      const to = place(stretches, s, at);
      const runs = playing && !to.waits;
      if (v.playbackRate !== speed) v.playbackRate = speed;
      if (runs && v.paused) void v.play().catch(() => undefined);
      if (!runs && !v.paused) v.pause();
      if (Math.abs(v.currentTime * 1000 - to.at) > (runs ? 250 : 40) && !v.seeking) seek(s, v, to.at);
    }
  }, [at, playing, speed, stretches, broken]);

  const jump = (to: number) => setAt(Math.max(0, Math.min(end, to)));
  const chapters = useMemo(() => {
    const of = p.scene.after ? "after" : "before";
    return (p.scene[of]?.recording.chapters ?? []).map((c) => ({ text: c.text, at: momentOf(stretches, of, c.at) }));
  }, [p.scene, stretches]);
  const accounts = shown.filter((s) => p.scene[s]?.recording.account);
  return (
    <div className="film" ref={here} data-alone={shown.length === 1}>
      <div className="sides">
        {shown.map((s) => {
          const c = p.scene[s];
          const own = place(stretches, s, at);
          return (
            <figure key={s}>
              <Of side={s} capture={c} alone={shown.length === 1 && s === "after"} />
              {broken[s] || !c?.recording.file ? (
                <p className="gone">{t("This recording cannot be played here. It may have been removed after its time. What happens in it is told below.")}</p>
              ) : (
                <video
                  ref={(v) => {
                    videos.current[s] = v;
                  }}
                  src={fileUrl(c.recording.file)}
                  muted
                  playsInline
                  preload="auto"
                  aria-label={t("{name}, {side}", { name: p.scene.name, side: nameOf(s) })}
                  onError={() => setBroken((b) => ({ ...b, [s]: true }))}
                  onLoadedMetadata={(e) => {
                    const length = e.currentTarget.duration * 1000;
                    if (Number.isFinite(length)) setFound((f) => ({ ...f, [s]: length }));
                    seek(s, e.currentTarget, place(stretches, s, now.current).at);
                  }}
                  onSeeked={(e) => {
                    // Someone may have gone elsewhere while it was still on its way here.
                    const to = place(stretches, s, now.current).at;
                    if (!playing && sought.current[s] !== to) seek(s, e.currentTarget, to);
                  }}
                  onClick={() => setPlaying(!playing)}
                />
              )}
              <figcaption dir="auto">{spoken(c, own.at)}</figcaption>
            </figure>
          );
        })}
      </div>
      <div className="play">
        <button type="button" className="button" onClick={() => (at >= end ? (setAt(0), setPlaying(true)) : setPlaying(!playing))}>
          {playing ? <Pause aria-hidden="true" /> : at >= end && end > 0 ? <RotateCcw aria-hidden="true" /> : <Play aria-hidden="true" />}
          {playing ? t("Pause") : at >= end && end > 0 ? t("Play again") : shown.length > 1 ? t("Play both") : t("Play")}
        </button>
        <div className="track">
          <input
            type="range"
            min={0}
            max={Math.max(1, Math.round(end))}
            step={100}
            value={Math.round(at)}
            aria-label={t("Moment in {name}", { name: p.scene.name })}
            aria-valuetext={t("{at} of {end}", { at: moment(at), end: moment(end) })}
            style={{ "--at": `${end ? (100 * at) / end : 0}%` } as React.CSSProperties}
            onChange={(e) => jump(Number(e.target.value))}
          />
          {end > 0 && chapters.map((c) => <i key={c.at} style={{ insetInlineStart: `${(100 * c.at) / end}%` }} />)}
        </div>
        <span className="tabular small muted">
          {moment(at)} / {moment(end)}
        </span>
        <select aria-label={t("Speed")} value={speed} onChange={(e) => setSpeed(Number(e.target.value))}>
          {SPEEDS.map((s) => (
            <option key={s} value={s}>
              {number(s)}×
            </option>
          ))}
        </select>
        <button type="button" className="icon-button" aria-label={t("Copy link to this moment")} title={t("Copy link to this moment")} onClick={() => void copyLink(p.subject, `${part}@${(at / 1000).toFixed(1)}`)}>
          <Link2 aria-hidden="true" />
        </button>
      </div>
      {chapters.length > 1 && (
        <ol className="chapters" aria-label={t("Chapters")}>
          {chapters.map((c, i) => (
            <li key={c.at}>
              <button type="button" aria-current={at >= c.at && at < (chapters[i + 1]?.at ?? Number.POSITIVE_INFINITY) ? "true" : undefined} onClick={() => jump(c.at)}>
                <span className="tabular muted">{moment(c.at)}</span> <span dir="auto">{c.text}</span>
              </button>
            </li>
          ))}
        </ol>
      )}
      {accounts.length > 0 && <Accounts scene={p.scene} of={accounts} />}
    </div>
  );
}

/** What happens in words, for people who cannot see it, and for agents. */
function Accounts(p: { scene: BeforeAfter; of: SideName[] }) {
  return (
    <details className="fold">
      <summary>{t("What happens, in words")}</summary>
      <div className="sides">
        {p.of.map((s) => (
          <div key={s}>
            {p.of.length > 1 && <strong>{nameOf(s)}</strong>}
            <p dir="auto">{p.scene[s]?.recording.account}</p>
          </div>
        ))}
      </div>
    </details>
  );
}

async function pixels(url: string): Promise<ImageData> {
  const image = new Image();
  image.src = url;
  await image.decode();
  const canvas = document.createElement("canvas");
  canvas.width = image.naturalWidth;
  canvas.height = image.naturalHeight;
  const context = canvas.getContext("2d", { willReadFrequently: true });
  if (!context) throw new Error("no canvas");
  context.drawImage(image, 0, 0);
  return context.getImageData(0, 0, canvas.width, canvas.height);
}

/** Two pictures: next to each other, or one over the other with an edge that moves. */
function Pictures(p: { scene: BeforeAfter }) {
  const [before, after] = [p.scene.before?.recording.file, p.scene.after?.recording.file];
  const [over, setOver] = useState(false);
  const [edge, setEdge] = useState(50);
  const [marks, setMarks] = useState<Region[]>();
  const [marked, setMarked] = useState(true);
  useEffect(() => {
    if (!before || !after) return;
    let stopped = false;
    Promise.all([pixels(fileUrl(before)), pixels(fileUrl(after))])
      .then(([a, b]) => !stopped && setMarks(regions(a, b)))
      .catch(() => undefined);
    return () => {
      stopped = true;
    };
  }, [before, after]);
  const picture = (side: SideName, file: string, children?: ReactNode) => (
    <div className="picture-frame">
      <img src={fileUrl(file)} alt={p.scene[side]?.recording.account || t("{name}, {side}", { name: p.scene.name, side: nameOf(side) })} />
      {children}
    </div>
  );
  const boxes = marked && marks?.map((r, i) => <i key={i} className="differs" style={{ left: `${r.x * 100}%`, top: `${r.y * 100}%`, width: `${r.width * 100}%`, height: `${r.height * 100}%` }} />);
  const alone = !before || !after;
  return (
    <div className="pictures">
      {!alone && (
        <div className="evidence-choices">
          <button type="button" className="button quiet" aria-pressed={!over} onClick={() => setOver(false)}>
            {t("Side by side")}
          </button>
          <button type="button" className="button quiet" aria-pressed={over} onClick={() => setOver(true)}>
            {t("One over the other")}
          </button>
          {marks && (
            <button type="button" className="button quiet" aria-pressed={marked} disabled={marks.length === 0} onClick={() => setMarked(!marked)}>
              {marks.length ? plural(marks.length, { one: "{n} part differs", other: "{n} parts differ" }) : t("Nothing differs")}
            </button>
          )}
        </div>
      )}
      {over && before && after ? (
        <div className="over">
          <div className="over-pictures" dir="ltr">
            {picture("after", after, boxes)}
            <div className="over-before" style={{ clipPath: `inset(0 ${100 - edge}% 0 0)` }}>
              {picture("before", before)}
            </div>
            <i className="edge" style={{ left: `${edge}%` }} />
          </div>
          <input type="range" dir="ltr" min={0} max={100} value={edge} aria-label={t("Where before ends and after begins")} onChange={(e) => setEdge(Number(e.target.value))} />
          <div className="over-names small muted" dir="ltr">
            <span>{t("Before")}</span>
            <span>{t("After")}</span>
          </div>
        </div>
      ) : (
        <div className="sides">
          {sides.map((s) => {
            const file = p.scene[s]?.recording.file;
            return file ? (
              <figure key={s}>
                <Of side={s} capture={p.scene[s]} />
                {picture(s, file, boxes)}
              </figure>
            ) : null;
          })}
        </div>
      )}
    </div>
  );
}

/** What a command or an API answered, before and after. */
function Outputs(p: { scene: BeforeAfter }) {
  const [before, after] = [p.scene.before?.recording.text, p.scene.after?.recording.text];
  const lines = useMemo(() => (before != null && after != null ? compare(before, after) : undefined), [before, after]);
  if (!lines) return <Snippet text={after ?? before ?? ""} label={p.scene.name} />;
  return lines.every((l) => l.before != null && l.after != null) ? (
    <>
      <p className="muted">{t("Both gave the same output.")}</p>
      <Snippet text={after ?? ""} label={p.scene.name} />
    </>
  ) : (
    <ChangedLines lines={lines} path={p.scene.name} />
  );
}

/** A recording by itself, with no other side. */
export const alone = (r: CheckShown): BeforeAfter | undefined =>
  r.recording ? { name: r.recording.scene, kind: r.kind, after: { evidence: r.id, check: r.check, commit: r.commit, current: true, reported: "reported" in r.source, at: r.at, recording: r.recording } } : undefined;

/** One thing before the change and after it (EV-14, EV-15). */
export function Scene(p: { scene: BeforeAfter; subject: string; bare?: boolean }) {
  const s = p.scene;
  const missing = sides.find((x) => !s[x]);
  const latest = s.after ?? s.before;
  return (
    <div className="scene">
      {!p.bare && (
        <header>
          <h3 dir="auto">{s.name}</h3>
          {missing && <span className="muted small">{missing === "before" ? t("Not captured before the change") : t("Not captured after the change")}</span>}
          {!missing && latest && (
            <span className="muted small">
              <Time at={latest.at} />
            </span>
          )}
        </header>
      )}
      {s.kind === "video" ? <Film scene={s} subject={p.subject} /> : s.kind === "output" ? <Outputs scene={s} /> : <Pictures scene={s} />}
    </div>
  );
}
