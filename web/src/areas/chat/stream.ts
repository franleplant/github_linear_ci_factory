// What this device knows of one conversation (G12, CHAT-16).
//
// Messages have numbers without gaps. The server says what changed since a position, each message
// as it is now, so taking the same answer twice does nothing and a lost one is asked for again.
// `crates/sim/src/chat.rs` runs the same rules against the real server, and `web/check/chat.test.ts`
// runs this file against the formal model of messages.
export type Numbered = { id: string; n: number };
export type Changes<M> = {
  messages: M[];
  /** The position to ask from next time. */
  at: number;
  more: boolean;
  /** The first number that is still kept. */
  first: number;
};

export class Stream<M extends Numbered> {
  /** The position up to which everything is known. */
  at = 0;
  /** The lowest number this device asked for. What came before is there but not loaded. */
  from = 1;
  private known = new Map<number, M>();
  private sorted: M[] = [];

  /** Starts with a page from the end of the conversation, as it was at a position. */
  open(messages: M[], from: number, at: number): void {
    this.known.clear();
    this.from = from;
    this.at = at;
    this.keep(messages);
  }
  /** Adds an earlier page, as it was at a position. */
  earlier(messages: M[], from: number, at: number): void {
    this.from = Math.min(this.from, from);
    // What is known already came later than this page was asked for, or is the same.
    this.keep(messages.filter((m) => !this.known.has(m.n)));
    // Changes to this page since then were passed over, because it was not here. Ask again.
    this.at = Math.min(this.at, at);
  }
  /** Takes what changed after a position. */
  take(after: number, c: Changes<M>): void {
    // Answers can overtake each other. This one is either known already, or came too soon.
    if (c.at < this.at || after > this.at) return;
    for (const n of this.known.keys()) if (n < c.first) this.known.delete(n);
    this.keep(c.messages);
    this.at = c.at;
  }
  private keep(messages: M[]): void {
    for (const m of messages) if (m.n >= this.from) this.known.set(m.n, m);
    this.sorted = [...this.known.values()].sort((a, b) => a.n - b.n);
  }
  get all(): M[] {
    return this.sorted;
  }
  get last(): number {
    return this.sorted.at(-1)?.n ?? 0;
  }
}

type Reaction = { emoji: string; count: number; mine: boolean; names: string[] };
/** A message as it will be once the server knows that somebody of this name reacts to it, or no longer does. */
export function reacted<M extends { reactions: Reaction[] }>(m: M, emoji: string, on: boolean, name: string): M {
  const there = m.reactions.find((r) => r.emoji === emoji);
  if ((there?.mine ?? false) === on) return m;
  if (!there) {
    // In the order of the server, so that it does not jump when its answer comes.
    const reactions = [...m.reactions, { emoji, count: 1, mine: true, names: [name] }].sort((a, b) => (a.emoji < b.emoji ? -1 : 1));
    return { ...m, reactions };
  }
  // Only the first few are named, so a list that is not complete says nothing of who comes after.
  const names = on ? (there.names.length === there.count ? [...there.names, name] : there.names) : there.names.filter((n) => n !== name);
  const now = { ...there, count: there.count + (on ? 1 : -1), mine: on, names };
  return { ...m, reactions: m.reactions.flatMap((r) => (r !== there ? [r] : now.count > 0 ? [now] : [])) };
}
