import { useEffect, useRef, useState } from "react";
import { usePrefs } from "./prefs";
import { MOST, type Matter, matter, places } from "./matter";

export type Part = {
  id: string;
  /** Shown when someone points at it. */
  name: string;
  /** How sure it is, from 0, a hollow bubble that is only said, to 1, a full pearl that is proved. */
  solid: number;
  /** Something shows that it does not hold. It cracks and comes loose. */
  broken?: boolean | undefined;
  /** Someone or something is at work on it now. */
  alive?: boolean | undefined;
};

type Ball = { now: number[]; to: number[]; speed: number[] };
const KEEPS_MOVING = 6000;
/** Frames in a row that took too long. After a few of them, bodies on this computer keep still. */
let late = 0;
const TOO_LATE = 6;

/**
 * An object as one body, made of its parts. It only shows again what the page says in words, so
 * screen readers skip it, and a page is complete without it. It comes to rest by itself and then
 * costs nothing.
 */
export function Body(p: { core: Part; parts: Part[] }) {
  const { theme } = usePrefs();
  const all = [p.core, ...p.parts].slice(0, MOST);
  const canvas = useRef<HTMLCanvasElement>(null);
  const balls = useRef<Ball[]>([]);
  const wake = useRef<() => void>(() => undefined);
  const [at, setAt] = useState<{ i: number; x: number; y: number } | null>(null);
  const [flat, setFlat] = useState(false);
  const what = JSON.stringify([all.map((x) => [x.solid, x.broken, x.alive]), at?.i]);

  useEffect(() => {
    const where = places(all.length, (i) => all[i]?.broken === true);
    for (let i = 0; i < MOST; i++) {
      const [x, w] = [all[i], where[i]];
      const old = balls.current[i];
      const to = x && w ? [w.x, w.y, w.z, w.r * (at?.i === i ? 1.08 : 1), x.solid, x.broken ? 1 : 0, x.alive ? 1 : 0, at?.i === i ? 1 : 0] : [old?.now[0] ?? 0, old?.now[1] ?? 0, 0, 0, 0, 0, 0, 0];
      // Each begins inside the core and comes out of it.
      balls.current[i] = { now: old?.now ?? [0, 0, 0, 0.02, x?.solid ?? 0, 0, 0, 0], to, speed: old?.speed ?? Array<number>(8).fill(0) };
    }
    wake.current();
  }, [what]);

  useEffect(() => {
    const e = canvas.current;
    if (!e) return;
    let draws: Matter | null = matter(e);
    if (!draws) {
      setFlat(true);
      return;
    }
    const calm = matchMedia("(prefers-reduced-motion: reduce)");
    const night = matchMedia("(prefers-color-scheme: dark)");
    let [frame, until, last, clock, pace] = [0, 0, 0, 0, 1];
    let seen = true;
    const turn = [0, 0];
    const lean = [0, 0];
    const draw = (ms: number) => {
      frame = 0;
      if (!draws || !seen) return;
      const box = e.getBoundingClientRect();
      const fine = Math.min(1.5, devicePixelRatio) * Math.min(1, 460 / Math.max(box.width, box.height, 1));
      const [w, h] = [Math.round(box.width * fine), Math.round(box.height * fine)];
      if (e.width !== w || e.height !== h) [e.width, e.height] = [w, h];
      if (last && ms - last > 60) late++;
      else if (late < TOO_LATE) late = 0;
      // Then it is a picture, drawn anew only when something about it changes.
      const still = calm.matches || draws.slow || late >= TOO_LATE;
      const alive = balls.current.some((b) => (b.to[6] ?? 0) > 0);
      const step = Math.min(50, ms - (last || ms));
      last = ms;
      pace += ((alive || ms < until ? 1 : 0) - pace) * Math.min(1, step / 600);
      // The same speed on every screen, however often it draws.
      const ticks = Math.max(1, Math.round(step / 16));
      clock += (step / 1000) * (still ? 0 : pace);
      let moving = false;
      for (const k of [0, 1]) {
        const d = ((lean[k] ?? 0) - (turn[k] ?? 0)) * Math.min(1, 0.07 * ticks);
        turn[k] = still ? 0 : (turn[k] ?? 0) + d;
        if (Math.abs(d) > 0.0005) moving = true;
      }
      const yaw = (turn[0] ?? 0) + Math.sin(clock * 0.45) * 0.14;
      const nod = (turn[1] ?? 0) + Math.sin(clock * 0.33) * 0.08;
      const [cy, sy, cn, sn] = [Math.cos(yaw), Math.sin(yaw), Math.cos(nod), Math.sin(nod)];
      const place = new Float32Array(MOST * 4);
      const made = new Float32Array(MOST * 4);
      balls.current.forEach((b, i) => {
        for (let k = 0; k < 8; k++) {
          const gap = (b.to[k] ?? 0) - (b.now[k] ?? 0);
          for (let n = 0; n < ticks; n++) {
            b.speed[k] = ((b.speed[k] ?? 0) + ((b.to[k] ?? 0) - (b.now[k] ?? 0)) * 0.03) * 0.83;
            b.now[k] = (b.now[k] ?? 0) + (b.speed[k] ?? 0);
          }
          if (still) b.now[k] = b.to[k] ?? 0;
          if (Math.abs(gap) > 0.002) moving = true;
        }
        const [x = 0, y = 0, z = 0, r = 0, ...rest] = b.now;
        const [x1, z1] = [x * cy + z * sy, z * cy - x * sy];
        place.set([x1, y * cn - z1 * sn, z1 * cn + y * sn, Math.max(0, r)], i * 4);
        made.set(rest.map((n) => Math.max(0, n)), i * 4);
      });
      const set = document.documentElement.dataset.theme;
      draws.draw(place, made, clock, set ? set === "dark" : night.matches);
      if (!still && (moving || pace > 0.02)) frame = requestAnimationFrame(draw);
      else last = 0;
    };
    const go = () => {
      until = performance.now() + KEEPS_MOVING;
      if (!frame) frame = requestAnimationFrame(draw);
    };
    wake.current = go;
    const follow = (ev: PointerEvent) => {
      if (draws?.slow || late >= TOO_LATE || calm.matches) return;
      const box = e.getBoundingClientRect();
      lean[0] = ((ev.clientX - box.left) / box.width - 0.5) * 0.9;
      lean[1] = ((ev.clientY - box.top) / box.height - 0.5) * 0.5;
      go();
    };
    const leave = () => {
      if (draws?.slow || late >= TOO_LATE || calm.matches) return;
      lean.fill(0);
      go();
    };
    const sight = new IntersectionObserver((x) => {
      seen = x[0]?.isIntersecting ?? true;
      if (seen) go();
    });
    const size = new ResizeObserver(go);
    const lost = () => {
      draws = null;
      setFlat(true);
    };
    sight.observe(e);
    size.observe(e);
    e.addEventListener("pointermove", follow);
    e.addEventListener("pointerleave", leave);
    e.addEventListener("webglcontextlost", lost);
    night.addEventListener("change", go);
    calm.addEventListener("change", go);
    go();
    return () => {
      cancelAnimationFrame(frame);
      wake.current = () => undefined;
      sight.disconnect();
      size.disconnect();
      e.removeEventListener("pointermove", follow);
      e.removeEventListener("pointerleave", leave);
      e.removeEventListener("webglcontextlost", lost);
      night.removeEventListener("change", go);
      calm.removeEventListener("change", go);
    };
  }, []);
  useEffect(() => wake.current(), [theme]);

  const point = (ev: React.PointerEvent) => {
    const box = ev.currentTarget.getBoundingClientRect();
    const half = box.height / 2;
    const [x, y] = [(ev.clientX - box.left - box.width / 2) / half, (box.top + half - ev.clientY) / half];
    // The parts lie over the core, so they come first.
    const near = places(all.length, (i) => all[i]?.broken === true).map((w, i) => ({ i, x: w.x, y: w.y + w.r, d: Math.hypot(w.x - x, w.y - y) - w.r + (i === 0 ? 0.12 : 0) }));
    const best = near.sort((a, b) => a.d - b.d)[0];
    if (!best || best.d > 0.06) setAt(null);
    else if (best.i !== at?.i) setAt(best);
  };
  const pointed = at ? all[at.i] : undefined;
  return (
    <div className="body" aria-hidden="true" data-flat={flat} onPointerMove={point} onPointerDown={point} onPointerLeave={() => setAt(null)}>
      <canvas ref={canvas} />
      {flat && places(all.length, (i) => all[i]?.broken === true).map((w, i) => <i key={all[i]?.id} data-broken={all[i]?.broken} style={{ "--x": w.x, "--y": w.y, "--r": w.r, "--solid": all[i]?.solid } as React.CSSProperties} />)}
      {at && pointed && <span data-name={pointed.name} style={{ "--x": at.x, "--y": at.y } as React.CSSProperties} />}
    </div>
  );
}
