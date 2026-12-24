// Conversations and messages on their way, for the screens. The rules are in `stream.ts` and
// `outbox.ts`, which are tested without a browser.
import { type QueryClient, useQueryClient } from "@tanstack/react-query";
import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { Refused, call, org, useGathered, useRead, useStart } from "../../api/client";
import type { About, MessageShown } from "../../api/ops.gen";
import { toast, useNames } from "../../ui";
import { type Leaving, Outbox } from "./outbox";
import { Stream, reacted } from "./stream";

/** How many messages a block has. The same as in `crates/chat`. */
const BLOCK = 50;

type Kept = { stream: Stream<MessageShown>; block: number; earlier: boolean };
const kept = new Map<string, Kept>();
const keptAs = (conversation: string) => `${org()} ${conversation}`;

export type Talk = {
  about: About;
  /** For a thread, the message it is under. */
  root: MessageShown | null;
  messages: MessageShown[];
  /** Whether there are earlier ones to load. */
  earlier: boolean;
};

async function gather(conversation: string): Promise<Talk> {
  const known = kept.get(keptAs(conversation));
  if (!known) {
    const page = await call("chat.read", { conversation });
    const stream = new Stream<MessageShown>();
    stream.open(page.messages, page.block * BLOCK + 1, page.about.changed);
    kept.set(keptAs(conversation), { stream, block: page.block, earlier: page.earlier });
    return { about: page.about, root: page.root ?? null, messages: stream.all, earlier: page.earlier };
  }
  const { stream } = known;
  for (;;) {
    const after = stream.at;
    const c = await call("chat.changes", { conversation, after });
    stream.take(after, c);
    if (c.more) continue;
    return { about: c.about, root: c.root ?? null, messages: stream.all, earlier: known.earlier && known.block * BLOCK >= c.first };
  }
}

const talkKey = (conversation: string) => ["chat.read", { conversation }];

export function useTalk(conversation: string) {
  const client = useQueryClient();
  const read = useGathered("chat.read", { conversation }, () => gather(conversation));
  const [busy, setBusy] = useState(false);
  /** Loads earlier messages, down to a number if one is given. */
  const earlier = async (downTo?: number): Promise<void> => {
    const known = kept.get(keptAs(conversation));
    if (!known || busy || known.block === 0) return;
    setBusy(true);
    try {
      do {
        const page = await call("chat.read", { conversation, block: known.block - 1 });
        known.block = page.block;
        known.earlier = page.earlier;
        known.stream.earlier(page.messages, page.block * BLOCK + 1, page.about.changed);
      } while (downTo !== undefined && known.earlier && known.block * BLOCK >= downTo);
      await client.refetchQueries({ queryKey: talkKey(conversation) });
    } finally {
      setBusy(false);
    }
  };
  return { read, earlier, busy };
}

/** Reacts to a message, or takes it back. It shows at once, and goes away again if it is refused. */
export function useReact() {
  const client = useQueryClient();
  const start = useStart();
  const me = useMe();
  const names = useNames();
  return async (message: string, emoji: string, on: boolean): Promise<void> => {
    const queryKey = ["chat.read"];
    // What is on its way does not know of this yet.
    await client.cancelQueries({ queryKey });
    const show = (m: MessageShown) => (m.id === message ? reacted(m, emoji, on, names(me ?? "")) : m);
    client.setQueriesData<Talk>({ queryKey }, (now) => now && { ...now, root: now.root && show(now.root), messages: now.messages.map(show) });
    try {
      await start("chat.react", { message, emoji, on });
    } catch (e) {
      if (e instanceof Refused) toast({ text: e.message, problem: true });
    } finally {
      void client.invalidateQueries({ queryKey });
    }
  };
}

/** Which block a message is in, and whether it is near enough to the end to load all from there. */
export const isNear = (n: number, last: number): boolean => last - n < 6 * BLOCK;
export const blockOf = (n: number): number => Math.floor((n - 1) / BLOCK);

export type Writing = { text: string; files: string[]; urgent?: boolean; in_channel_too?: boolean; reaches?: number };
export type Waiting = Leaving<Writing>;

const listeners = new Set<() => void>();
let version = 0;
const tell = () => {
  version += 1;
  for (const l of listeners) l();
};
/** What the messages that were sent from this page became, so that none is shown twice. */
const became = new Map<string, string>();
const boxes = new Map<string, Outbox<Writing>>();

/** An answer that says nothing about the message itself: it may have arrived, or can later. */
const UNKNOWN = ["offline", "unavailable", "broken", "sign_in"];

function outbox(client: QueryClient): Outbox<Writing> {
  const name = org();
  const known = boxes.get(name);
  if (known) return known;
  const at = `chat.outbox.${name}`;
  const box = new Outbox<Writing>({
    shelf: { read: () => localStorage.getItem(at), write: (text) => localStorage.setItem(at, text) },
    send: async ({ key, conversation, input }) => {
      const { message, cannot_read, unclear } = await call("chat.post", { conversation, ...input }, { key });
      became.set(key, message.id);
      if (cannot_read.length || unclear.length) said({ cannot_read, unclear });
      // It leaves the list of those waiting when the conversation has it.
      await client.refetchQueries({ queryKey: talkKey(conversation) }).catch(() => undefined);
      void client.invalidateQueries({ queryKey: ["chat.overview"] });
    },
    judge: (e) => {
      if (!(e instanceof Refused) || UNKNOWN.includes(e.refusal.code)) return "lost";
      const reaches = (e.refusal.detail as { reaches?: number } | undefined)?.reaches;
      return { problem: e.refusal.message, ...(reaches ? { reaches } : {}) };
    },
    // Sooner, when the device says that the connection is back.
    pause: (tries) =>
      new Promise((done) => {
        const go = () => {
          clearTimeout(timer);
          removeEventListener("online", go);
          done();
        };
        const timer = setTimeout(go, Math.min(500 * 2 ** tries, 15_000));
        addEventListener("online", go);
      }),
    changed: tell,
  });
  boxes.set(name, box);
  addEventListener("storage", (e) => e.key === at && tell());
  return box;
}

/** Who was mentioned but cannot read it, or could be several people. MessageShown under the composer. */
type Remark = { cannot_read: string[]; unclear: string[] };
let remark: Remark | null = null;
const said = (r: Remark | null) => {
  remark = r;
  tell();
};

const subscribe = (l: () => void) => {
  listeners.add(l);
  return () => listeners.delete(l);
};

/** Messages of a conversation that the server does not have yet, or did not take. */
export function useOutbox(conversation: string, messages: MessageShown[] | undefined, me: string | undefined) {
  const box = outbox(useQueryClient());
  useSyncExternalStore(subscribe, () => version);
  const sent = new Set(became.values());
  // The message can arrive before the answer to sending it does.
  const arrived = messages?.filter((m) => m.by === me && !sent.has(m.id)) ?? [];
  const waiting = box.all().filter((w) => {
    if (w.conversation !== conversation) return false;
    const id = became.get(w.key);
    if (id && messages?.some((m) => m.id === id)) return false;
    const i = w.problem ? -1 : arrived.findIndex((m) => m.n > w.after && m.at >= w.written - 60_000 && m.text === w.input.text.trim());
    if (i >= 0) arrived.splice(i, 1);
    return i < 0;
  });
  return {
    waiting,
    remark,
    forget: () => said(null),
    post: (input: Writing) => {
      if (remark) said(null);
      box.add({ key: crypto.randomUUID(), conversation, input, written: Date.now(), after: messages?.at(-1)?.n ?? 0 });
    },
    again: (key: string, input?: Writing) => box.again(key, input),
    discard: (key: string) => box.discard(key),
  };
}

/** Sends what an earlier visit left behind, whichever conversation it is in. */
export function useOutboxAtStart(): Waiting[] {
  const box = outbox(useQueryClient());
  useEffect(() => box.start(), [box]);
  useSyncExternalStore(subscribe, () => version);
  return box.all();
}

/** Up to which message they had read before this visit, for catching up after the rest was seen. */
export const visits = new Map<string, number>();

export const useMe = (): string | undefined => useRead("access.me", {}).data?.id;

/** Whether the person can see the page now, and not only have it open. */
export function useLooking(): boolean {
  return useSyncExternalStore(
    (l) => {
      const all = ["focus", "blur"] as const;
      for (const e of all) addEventListener(e, l);
      document.addEventListener("visibilitychange", l);
      return () => {
        for (const e of all) removeEventListener(e, l);
        document.removeEventListener("visibilitychange", l);
      };
    },
    () => document.visibilityState === "visible" && document.hasFocus(),
  );
}

/** What someone began to write, kept on the server for all their devices (CHAT-2). */
export function useDraft(conversation: string) {
  const drafts = useRead("chat.drafts", {});
  const saved = drafts.data?.drafts.find((d) => d.conversation === conversation)?.text ?? "";
  const wanted = useRef<string | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const store = async (): Promise<void> => {
    const text = wanted.current;
    if (text === null) return;
    try {
      await call("chat.save_draft", { conversation, text });
      if (wanted.current === text) wanted.current = null;
      else await store();
    } catch (e) {
      // Refused for good, such as after leaving the channel. The text stays in the composer.
      if (e instanceof Refused && !UNKNOWN.includes(e.refusal.code)) wanted.current = null;
      else timer.current = setTimeout(() => void store(), 5000);
    }
  };
  const latest = useRef(store);
  latest.current = store;
  useEffect(
    () => () => {
      clearTimeout(timer.current);
      void latest.current();
    },
    [conversation],
  );
  return {
    ready: !drafts.isPending,
    saved,
    save: (text: string) => {
      wanted.current = text;
      clearTimeout(timer.current);
      timer.current = setTimeout(() => void store(), text ? 700 : 0);
    },
  };
}
