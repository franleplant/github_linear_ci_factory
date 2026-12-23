// Messages on their way to the server (CHAT-16). Each is kept in this browser until the server
// has it, and is sent with a key of its own, so it arrives once however often it is tried. One
// that is refused stays, with the reason, until whoever wrote it decides.
export type Leaving<I> = {
  key: string;
  conversation: string;
  input: I;
  /** Milliseconds since 1970. */
  written: number;
  /** The newest message known when it was written. It comes after that one. */
  after: number;
  /** Why the server did not take it. */
  problem?: string;
  /** For a message that reaches many: how many, if they agree. */
  reaches?: number;
};
export type Shelf = { read: () => string | null; write: (text: string) => void };
export type Verdict = { problem: string; reaches?: number } | "lost";

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

export class Outbox<I> {
  private shelf: Shelf;
  private send: (m: Leaving<I>) => Promise<void>;
  private judge: (error: unknown) => Verdict;
  private pause: (tries: number) => Promise<void>;
  private changed: () => void;
  private busy = new Set<string>();

  constructor(p: {
    shelf: Shelf;
    /** Resolves once the server has it. */
    send: (m: Leaving<I>) => Promise<void>;
    /** Whether an error means that nobody knows, or that the server said no. */
    judge: (error: unknown) => Verdict;
    pause: (tries: number) => Promise<void>;
    changed: () => void;
  }) {
    this.shelf = p.shelf;
    this.send = p.send;
    this.judge = p.judge;
    this.pause = p.pause;
    this.changed = p.changed;
  }

  /** Read each time, because another tab writes there too. */
  all(): Leaving<I>[] {
    try {
      const all: unknown = JSON.parse(this.shelf.read() ?? "[]");
      return Array.isArray(all) ? (all as Leaving<I>[]) : [];
    } catch {
      return [];
    }
  }
  private set(all: Leaving<I>[]): void {
    this.shelf.write(JSON.stringify(all));
    this.changed();
  }
  private change(key: string, f: (m: Leaving<I>) => Leaving<I>): void {
    this.set(this.all().map((m) => (m.key === key ? f(m) : m)));
  }

  add(m: Leaving<I>): void {
    this.set([...this.all(), m]);
    this.start();
  }
  /** Tries a refused one again, perhaps changed. */
  again(key: string, input?: I): void {
    this.change(key, ({ problem: _, reaches: __, ...m }) => ({ ...m, input: input ?? m.input }));
    this.start();
  }
  discard(key: string): void {
    this.set(this.all().filter((m) => m.key !== key));
  }

  /** Sends what waits, in each conversation in the order it was written. */
  start(): void {
    for (const c of new Set(this.all().map((m) => m.conversation))) void this.run(c);
  }
  private async run(conversation: string): Promise<void> {
    if (this.busy.has(conversation)) return;
    this.busy.add(conversation);
    try {
      for (let tries = 0; ; ) {
        const next = this.all().find((m) => m.conversation === conversation && !m.problem);
        if (!next) return;
        try {
          await this.send(next);
          this.discard(next.key);
          tries = 0;
        } catch (e) {
          const verdict = this.judge(e);
          if (verdict === "lost") await this.pause(tries++);
          // Unless it was changed meanwhile, in another tab, and is being tried again.
          else this.change(next.key, (m) => (same(m.input, next.input) ? { ...m, ...verdict } : m));
        }
      }
    } finally {
      this.busy.delete(conversation);
    }
  }
}
