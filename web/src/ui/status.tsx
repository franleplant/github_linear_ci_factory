import type { ReactNode } from "react";

const ring = { cx: 7, cy: 7, fill: "none", stroke: "currentColor", strokeWidth: 1.6 };
const marks = {
  /** Not begun. */
  empty: <circle {...ring} r="5.2" />,
  /** Not planned yet, or a draft. */
  dashed: <circle {...ring} r="5.2" strokeDasharray="2.1 2" />,
  /** Under way. */
  half: (
    <>
      <circle {...ring} r="5.2" />
      <path d="M7 3.6a3.4 3.4 0 0 1 0 6.8z" fill="currentColor" />
    </>
  ),
  /** Finished well, passed, or supported. */
  done: (
    <>
      <circle cx="7" cy="7" r="6" fill="currentColor" />
      <path d="M4.2 7.3l1.9 1.9 3.7-4.2" fill="none" stroke="var(--surface)" strokeWidth="1.6" />
    </>
  ),
  /** Called off. */
  crossed: <path d="M3.2 3.2l7.6 7.6M10.8 3.2l-7.6 7.6" stroke="currentColor" strokeWidth="1.7" />,
  /** Failed, or contradicted. */
  failed: (
    <>
      <path d="M4.5 1h5L13 4.5v5L9.500 13h-5L1 9.500v-5z" fill="currentColor" />
      <path d="M4.800 4.800l4.400 4.400M9.200 4.800L4.800 9.200" stroke="var(--surface)" strokeWidth="1.6" />
    </>
  ),
  /** Waiting for someone or something. */
  paused: (
    <>
      <circle {...ring} r="5.2" />
      <path d="M5.500 4.800v4.400M8.500 4.800v4.400" stroke="currentColor" strokeWidth="1.6" />
    </>
  ),
  /** Needs attention. */
  warn: (
    <>
      <path d="M7 1.500l6 11H1z" fill="currentColor" />
      <path d="M7 5.200v3.300M7 10v1.300" stroke="var(--surface)" strokeWidth="1.5" />
    </>
  ),
};
export type Mark = keyof typeof marks;
export type Tone = "active" | "good" | "wait" | "bad";

/** A state as a shape and a word, never as color alone. */
export function StatusMark(p: { mark: Mark; tone?: Tone; children: ReactNode }) {
  return (
    <span className="status" data-tone={p.tone}>
      <svg viewBox="0 0 14 14" aria-hidden="true">
        {marks[p.mark]}
      </svg>
      <span>{p.children}</span>
    </span>
  );
}

/** A small fact beside a title, such as "Private" or "Untrusted". */
export function Tag(p: { tone?: Tone; long?: boolean; children: ReactNode }) {
  return (
    <span className="tag" data-tone={p.tone} data-long={p.long}>
      {p.children}
    </span>
  );
}
