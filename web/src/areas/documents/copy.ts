// One writer's copy of a document that several people write in, without the server or the screen.
//
// The server puts edits in order and only takes one that was made to the newest text. So a copy
// holds what the server has at some version, and what was typed here since. When others were
// first, their edits are moved past what was typed here, and that past theirs.
// `web/check/copy.test.ts` checks that all copies end up the same.
//
// The server counts characters, and the browser half characters: 😀 is one there and two here.
import { ChangeSet, Text } from "@codemirror/state";

export type Put = { at: number; remove: number; insert: string };
/** As the server gives it, where nothing taken out or put in can be left out. */
type Given = { at: number; remove?: number; insert?: string };

/** How many characters come before each of these places, which are in order. */
function* counted(text: string, places: Iterable<number>): Generator<number> {
  let [at, n] = [0, 0];
  for (const place of places) {
    for (; at < place; n++) at += (text.codePointAt(at) ?? 0) > 0xffff ? 2 : 1;
    yield n;
  }
}
/** The other way round. */
function* found(text: string, places: Iterable<number>): Generator<number> {
  let [at, n] = [0, 0];
  for (const place of places) {
    for (; n < place; n++) at += (text.codePointAt(at) ?? 0) > 0xffff ? 2 : 1;
    yield at;
  }
}
export const toServer = (text: string, places: number[]): number[] => [...counted(text, places)];
export const fromServer = (text: string, places: number[]): number[] => [...found(text, places)];

function putsOf(base: string, changes: ChangeSet): Put[] {
  const all: { from: number; to: number; insert: string }[] = [];
  changes.iterChanges((from, to, _from, _to, insert) => all.push({ from, to, insert: insert.toString() }));
  const places = toServer(base, all.flatMap((c) => [c.from, c.to]));
  return all.map((c, i) => ({ at: places[2 * i] ?? 0, remove: (places[2 * i + 1] ?? 0) - (places[2 * i] ?? 0), insert: c.insert }));
}
function changesOf(base: Text, puts: Given[]): ChangeSet {
  const places = fromServer(base.toString(), puts.flatMap((p) => [p.at, p.at + (p.remove ?? 0)]));
  return ChangeSet.of(
    puts.map((p, i) => ({ from: places[2 * i] ?? 0, to: places[2 * i + 1] ?? 0, insert: Text.of((p.insert ?? "").split("\n")) })),
    base.length,
  );
}

export class Copy {
  /** What the server has at `version`. */
  base: Text;
  version: number;
  /** What was typed here since, without what is on its way. */
  private typed: ChangeSet;
  private onItsWay: ChangeSet | undefined;

  constructor(version: number, text: string) {
    this.version = version;
    this.base = Text.of(text.split("\n"));
    this.typed = ChangeSet.empty(this.base.length);
  }
  type(changes: ChangeSet): void {
    this.typed = this.typed.compose(changes);
  }
  /** Whether something here is not known to be with the server. */
  get waits(): boolean {
    return this.onItsWay !== undefined || !this.typed.empty;
  }
  /** What to send now. It then has either `landed` or was `refused`. */
  take(): { version: number; puts: Put[] } | undefined {
    if (this.onItsWay || this.typed.empty) return undefined;
    const puts = putsOf(this.base.toString(), this.typed);
    this.onItsWay = this.typed;
    this.typed = ChangeSet.empty(this.onItsWay.newLength);
    return { version: this.version, puts };
  }
  landed(version: number): void {
    if (!this.onItsWay) return;
    this.base = this.onItsWay.apply(this.base);
    this.version = version;
    this.onItsWay = undefined;
  }
  refused(): void {
    if (this.onItsWay) this.typed = this.onItsWay.compose(this.typed);
    this.onItsWay = undefined;
  }
  /** Takes in an edit by someone else, and gives what it changes in the text as it is here. */
  receive(puts: Given[]): ChangeSet {
    if (this.onItsWay) throw new Error("take in edits only while nothing is on its way");
    const theirs = changesOf(this.base, puts);
    // Where both wrote at the same place, theirs comes first, because the server had it first.
    const here = theirs.map(this.typed, true);
    this.typed = this.typed.map(theirs);
    this.base = theirs.apply(this.base);
    this.version += 1;
    return here;
  }
  /** A place in the server's text, in the text as it is here. */
  place(at: number, side: -1 | 1): number {
    const [there = 0] = fromServer(this.base.toString(), [at]);
    const all = this.onItsWay ? this.onItsWay.compose(this.typed) : this.typed;
    return all.mapPos(there, side);
  }
}
