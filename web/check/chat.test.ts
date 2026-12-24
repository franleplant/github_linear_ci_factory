// The web app's own part in G12 and CHAT-16: what it shows and what it sends, run against the
// behaviours of the TLA+ model `Messages` and against networks that lose things at random.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { type Leaving, Outbox } from "../src/areas/chat/outbox.ts";
import { type Changes, Stream, reacted } from "../src/areas/chat/stream.ts";

type Said = { id: string; n: number; text: string };

/** The least a server has to do: number what is new, and know a key it has seen. */
class Server {
  stored: Said[] = [];
  /** Which message changed at each position. */
  log: number[] = [];
  /** The first number still kept. */
  first = 1;
  post(key: string, text: string): void {
    if (this.stored.some((m) => m.id === key)) return;
    this.stored.push({ id: key, n: this.stored.length + 1, text });
    this.log.push(this.stored.length);
  }
  edit(n: number, text: string): void {
    this.stored[n - 1] = { ...(this.stored[n - 1] as Said), text };
    this.log.push(n);
  }
  changes(after: number, limit: number): Changes<Said> {
    const newest = new Map<number, number>();
    this.log.forEach((n, i) => newest.set(n, i + 1));
    const all = [...newest].filter(([, at]) => at > after).filter(([n]) => n >= this.first).sort((a, b) => a[1] - b[1]);
    const some = all.slice(0, limit);
    const more = all.length > some.length;
    const at = more ? (some.at(-1)?.[1] ?? after) : Math.max(after, this.log.length);
    return { messages: some.map(([n]) => this.stored[n - 1] as Said), at, more, first: this.first };
  }
}
const turn = () => new Promise<void>((r) => setImmediate(() => r()));

type Step = { action: [string, ...unknown[]]; state: { stored: string[]; state: Record<string, string>; view: Record<string, string[]> } };

test("does what the message model does, in every exported behaviour", async () => {
  const lines = readFileSync(new URL("../../spec/traces/Messages.jsonl", import.meta.url), "utf8").trim().split("\n");
  const seen = new Map<string, number>();
  for (const [b, line] of lines.entries()) {
    const { steps } = JSON.parse(line) as { steps: Step[] };
    const server = new Server();
    const readers: Record<string, Stream<Said>> = { r1: new Stream(), r2: new Stream() };
    // Each message has a writer of its own, because in the model they are sent side by side.
    const writers = Object.keys(steps[0]?.state.state ?? {}).map((m) => {
      let text: string | null = null;
      let settle: { ok: () => void; lost: () => void } | undefined;
      const w = {
        m,
        written: false,
        waits: () => (JSON.parse(text ?? "[]") as unknown[]).length > 0,
        ack: () => settle?.ok(),
        lose: () => settle?.lost(),
        make: () =>
          new Outbox<string>({
            shelf: { read: () => text, write: (x) => (text = x) },
            send: () => new Promise((ok, no) => (settle = { ok, lost: () => no("lost") })),
            judge: () => "lost",
            pause: async () => {},
            changed: () => {},
          }),
        outbox: undefined as Outbox<string> | undefined,
      };
      w.outbox = w.make();
      return w;
    });
    const writer = (m: unknown) => writers.find((w) => w.m === m) as (typeof writers)[number];
    for (const [i, { action, state }] of steps.entries()) {
      const [name, about] = action;
      seen.set(name, (seen.get(name) ?? 0) + 1);
      if (name === "send") {
        const w = writer(about);
        if (w.written) w.lose();
        else w.outbox?.add({ key: w.m, conversation: "c", input: w.m, written: 0, after: 0 });
        w.written = true;
      } else if (name === "receive") server.post(about as string, about as string);
      else if (name === "ack") writer(about).ack();
      else if (name === "show_push") {
        const [r, n] = about as [string, number];
        const s = readers[r] as Stream<Said>;
        if (n === s.last + 1) s.take(s.at, server.changes(s.at, 1));
      } else if (name === "catch_up") {
        const s = readers[about as string] as Stream<Said>;
        for (let more = true; more; ) {
          const c = server.changes(s.at, 2);
          s.take(s.at, c);
          more = c.more;
        }
      } else if (name === "crash") {
        // The browser is closed as well. What waits there is sent when it opens again.
        for (const w of writers) {
          w.outbox = w.make();
          w.outbox.start();
        }
      }
      for (let n = 0; n < 4; n++) await turn();
      const at = `behaviour ${b}, step ${i}: ${JSON.stringify(action)}`;
      for (const [r, s] of Object.entries(readers)) {
        assert.deepEqual(s.all.map((m) => m.text), state.view[r], `${at}: ${r} sees`);
        assert.deepEqual(s.all.map((m) => m.n), s.all.map((_, k) => k + 1), `${at}: ${r} has no gaps`);
      }
      for (const w of writers) {
        const shown = !w.written ? "draft" : w.waits() ? "sending" : "sent";
        assert.equal(shown, state.state[w.m], `${at}: ${w.m} is shown as`);
      }
    }
  }
  for (const a of ["send", "ack", "catch_up", "show_push", "crash", "lose_ack"]) assert.ok((seen.get(a) ?? 0) > 10, a);
});

/** Always the same numbers for a seed, so that a failure can be repeated. */
const dice = (seed: number) => () => {
  seed = (seed + 0x6d2b79f5) | 0;
  let x = Math.imul(seed ^ (seed >>> 15), 1 | seed);
  x = (x + Math.imul(x ^ (x >>> 7), 61 | x)) ^ x;
  return ((x ^ (x >>> 14)) >>> 0) / 2 ** 32;
};

test("sends each message once and in order over a network that loses requests and answers", async () => {
  let lost = 0;
  let refused = 0;
  for (let seed = 0; seed < 300; seed++) {
    const roll = dice(seed);
    const server = new Server();
    let shelf: string | null = null;
    const no = new Set<string>();
    const make = () =>
      new Outbox<string>({
        shelf: { read: () => shelf, write: (x) => (shelf = x) },
        send: async (m: Leaving<string>) => {
          await turn();
          if (roll() < 0.3) throw "lost";
          if (no.has(m.key) && m.input !== "changed") throw "no";
          server.post(m.key, m.input);
          if (roll() < 0.3) throw "lost";
        },
        judge: (e) => (e === "lost" ? (lost++, "lost") : (refused++, { problem: "No" })),
        pause: async () => turn(),
        changed: () => {},
      });
    let box = make();
    const wrote: string[] = [];
    for (let i = 0; i < 8; i++) {
      const key = `k${i}`;
      if (roll() < 0.2) no.add(key);
      wrote.push(key);
      box.add({ key, conversation: "c", input: key, written: i, after: 0 });
      // The page is loaded again now and then. The old one may still be sending.
      if (roll() < 0.2) (box = make()).start();
      if (roll() < 0.5) await turn();
    }
    for (let n = 0; n < 400 && box.all().some((m) => !m.problem); n++) await turn();
    assert.deepEqual(server.stored.map((m) => m.id), wrote.filter((k) => !no.has(k)), `seed ${seed}`);
    assert.deepEqual(box.all().map((m) => [m.key, m.problem]), [...no].map((k) => [k, "No"]), `seed ${seed}: what was refused is kept`);
    for (const k of no) box.again(k, "changed");
    for (let n = 0; n < 400 && box.all().length; n++) await turn();
    assert.equal(box.all().length, 0, `seed ${seed}`);
    assert.equal(server.stored.length, wrote.length, `seed ${seed}: once each`);
  }
  assert.ok(lost > 500 && refused > 100, `${lost} lost, ${refused} refused`);
});

test("shows a conversation as it is after any mix of pages, changes, and answers that are late or lost", () => {
  for (let seed = 0; seed < 2000; seed++) {
    const roll = dice(seed);
    const server = new Server();
    const s = new Stream<Said>();
    for (let i = 0; i < 12; i++) server.post(`before ${i}`, `before ${i}`);
    /** Answers on their way. They arrive in any order, or never. */
    const coming: (() => void)[] = [];
    let opened = false;
    let asked = Infinity;
    for (let i = 0; i < 60; i++) {
      const what = roll();
      if (what < 0.35) server.post(`k${i}`, `text ${i}`);
      else if (what < 0.5 && server.stored.length) server.edit(1 + Math.floor(roll() * server.stored.length), `edit ${i}`);
      else if (what < 0.53) server.first = Math.min(server.first + 2, server.stored.length);
      else if (!opened) {
        const from = Math.max(server.first, server.stored.length - 4);
        s.open(server.stored.slice(from - 1), from, server.log.length);
        asked = from;
        opened = true;
      } else if (what < 0.6 && asked > server.first && asked === s.from) {
        const from = Math.max(server.first, asked - 3);
        const page = server.stored.slice(from - 1, asked - 1);
        const at = server.log.length;
        asked = from;
        coming.push(() => s.earlier(page, from, at));
      } else if (what < 0.75) {
        const after = s.at;
        const c = server.changes(after, 1 + Math.floor(roll() * 3));
        coming.push(() => s.take(after, c));
      } else if (coming.length) {
        const [arrives] = coming.splice(Math.floor(roll() * coming.length), 1);
        if (roll() < 0.8) arrives?.();
        else if (asked !== s.from) asked = s.from;
      }
    }
    if (!opened) s.open([], 1, 0);
    for (const late of coming) late();
    for (let more = true; more; ) {
      const c = server.changes(s.at, 2);
      s.take(s.at, c);
      more = c.more;
    }
    // Until an answer comes, a device cannot know that something expired. One always does.
    s.take(s.at, server.changes(s.at, 2));
    assert.deepEqual(s.all, server.stored.slice(Math.max(s.from, server.first) - 1), `seed ${seed}`);
  }
});

/** What `show` in `crates/chat/src/reading.rs` answers for these reactions, in the order they are kept. */
function shown(by: Map<string, string[]>, me: string) {
  const emojis = [...by].filter(([, who]) => who.length > 0).sort(([a], [b]) => (a < b ? -1 : 1));
  return emojis.map(([emoji, who]) => ({ emoji, count: who.length, mine: who.includes(me), names: who.slice(0, 10) }));
}

test("a reaction shows at once what the server will answer", () => {
  for (let seed = 1; seed <= 500; seed++) {
    const roll = dice(seed);
    const pick = <T>(all: T[]): T => all[Math.floor(roll() * all.length)] as T;
    const emojis = ["👍", "🎉", ":shipit:", "☕"];
    const others = Array.from({ length: 14 }, (_, n) => `other ${n}`);
    const by = new Map(emojis.map((e) => [e, others.filter(() => roll() < 0.4)]));
    let m = { id: "m", reactions: shown(by, "zoe") };
    for (let n = 0; n < 6; n++) {
      const [emoji, on] = [pick(emojis), roll() < 0.5];
      const who = (by.get(emoji) ?? []).filter((w) => w !== "zoe");
      by.set(emoji, on ? [...who, "zoe"] : who);
      m = reacted(m, emoji, on, "zoe");
      const plain = (all: typeof m.reactions) => all.map(({ names: _, ...r }) => r);
      assert.deepEqual(plain(m.reactions), plain(shown(by, "zoe")), `seed ${seed}`);
      // Names after the tenth are not known here, so only that nobody is named who is not there.
      for (const r of m.reactions) assert.ok(r.names.every((w) => by.get(r.emoji)?.includes(w)) && r.names.length <= r.count);
    }
  }
});
