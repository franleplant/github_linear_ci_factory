// The time that the server believes it is. scripts/day.sh builds one that adds what a file says to the
// computer's clock, so a day of work takes minutes and has the times of a day.
import { renameSync, writeFileSync } from "node:fs";

const file = process.env.DAY_CLOCK ?? "";
export const MINUTE = 60_000;

/** By how much the server's clock differs from this one. */
let offset = Number.NEGATIVE_INFINITY;

/** Says that it is `at` from now on. Time goes on from there, and never back. */
export function setClock(at: number): void {
  if (!file) throw new Error("Run this with scripts/day.sh, which can change what time it is.");
  offset = Math.max(offset, Math.round(at - Date.now()));
  // In one step, so that the server never reads half of it.
  writeFileSync(`${file}.next`, String(offset));
  renameSync(`${file}.next`, file);
}

/** What time the server believes it is. */
export const serverTime = (): number => Date.now() + (Number.isFinite(offset) ? offset : 0);

/** What it says, and which step it was. */
const brief = (e: unknown): string => {
  const [said = "", ...from] = (e instanceof Error ? (e.stack ?? e.message) : String(e)).split(/\n(?= +at )/);
  return [said, from.find((x) => x.includes("day.spec"))].join("\n");
};

/** Things to do, each at its time. What is done can add more. */
export class Schedule {
  private readonly all: { at: number; n: number; what: () => Promise<void> }[] = [];
  private n = 0;
  private now = 0;
  /** What went wrong. The day goes on, so that one run shows all of it. */
  readonly wrong: string[] = [];
  /** `start` is when the day began. */
  constructor(private readonly start: number) {}

  /** `minutes` after the day began. */
  at(minutes: number, what: () => Promise<void>): void {
    this.all.push({ at: minutes, n: this.n++, what });
  }
  /** `minutes` after what is being done now. */
  after(minutes: number, what: () => Promise<void>): void {
    this.at(this.now + minutes, what);
  }
  /** Does everything up to a time, in order. What comes later stays undone, as at the end of any day. */
  async until(minutes: number): Promise<number> {
    let done = 0;
    for (;;) {
      let first = -1;
      for (const [i, x] of this.all.entries()) {
        const best = this.all[first];
        if (!best || x.at < best.at || (x.at === best.at && x.n < best.n)) first = i;
      }
      const next = this.all[first];
      if (!next || next.at > minutes) return done;
      this.all.splice(first, 1);
      this.now = next.at;
      setClock(this.start + next.at * MINUTE);
      await next.what().catch((e) => this.wrong.push(brief(e)));
      done++;
    }
  }
}

/** The same choices for the same seed. */
export class Chance {
  constructor(private state: number) {}
  next(): number {
    this.state = (this.state + 0x6d2b79f5) | 0;
    let x = Math.imul(this.state ^ (this.state >>> 15), 1 | this.state);
    x = (x + Math.imul(x ^ (x >>> 7), 61 | x)) ^ x;
    return ((x ^ (x >>> 14)) >>> 0) / 2 ** 32;
  }
  between(low: number, high: number): number {
    return low + this.next() * (high - low);
  }
  pick<T>(all: readonly T[]): T {
    const one = all[Math.floor(this.next() * all.length)];
    if (one === undefined) throw new Error("There is nothing to pick from.");
    return one;
  }
  mix<T>(all: readonly T[]): T[] {
    return all.map((x) => ({ x, at: this.next() })).sort((a, b) => a.at - b.at).map(({ x }) => x);
  }
}
