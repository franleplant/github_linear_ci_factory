import { ArrowDown, Bot, RotateCw } from "lucide-react";
import { Fragment, type KeyboardEvent, type ReactNode, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { useLocation } from "react-router";
import { call, useRead } from "../../api/client";
import type { Card, MessageShown } from "../../api/ops.gen";
import { fromServer, list, moment, plural, rich, t } from "../../text";
import { Avatar, Loaded, Notice, Said, Time, useMembers, useNames } from "../../ui";
import { Composer } from "./Composer";
import { NewDirect, others } from "./Direct";
import { Asking, Cards, Message, type Place, posted } from "./Message";
import { type Talk, type Waiting, blockOf, isNear, useLooking, useMe, useOutbox, useTalk, visits } from "./talk";
import "./chat.css";
import { day, sameVoice } from "./parts";

const folds = (m: MessageShown): boolean => posted(m) || (m.automatic && m.author.kind === "agent" && !m.progress);
/** How many posts of one automation in a row are shown before the earlier ones fold (CHAT-14). */
const FOLD = 3;
/** From how many posts of agents in a row the earlier ones fold, whoever of them wrote, and also when they are new. */
const MANY = 8;

function dayName(at: number): string {
  const today = new Date();
  const yesterday = new Date(today);
  yesterday.setDate(today.getDate() - 1);
  if (day(at) === today.toDateString()) return t("Today");
  if (day(at) === yesterday.toDateString()) return t("Yesterday");
  const other = new Date(at).getFullYear() !== today.getFullYear();
  return moment(at, { weekday: "long", month: "long", day: "numeric", ...(other ? { year: "numeric" } : {}) });
}

/** Messages in order, with days, what is new, and posts of one automation in a row folded. */
function Lines(p: { messages: MessageShown[]; place: Place; newFrom: number | null; here: number | null; me: string | undefined }) {
  const [unfolded, setUnfolded] = useState<ReadonlySet<string>>(new Set());
  const last = p.messages.at(-1);
  const folding = useMemo(() => {
    const hidden = new Map<string, string>();
    const count = new Map<string, number>();
    const several = new Set<string>();
    // Nothing that asks for an answer, is talked about or names them disappears.
    const stays = (m: MessageShown) => Boolean(m.decision || m.thread || m.urgent || m.n === p.here || (p.me && m.text.includes(`@member:${p.me}`)));
    for (let i = 0; i < p.messages.length; ) {
      const first = p.messages[i] as MessageShown;
      let end = i + 1;
      while (folds(first) && end < p.messages.length && folds(p.messages[end] as MessageShown) && p.messages[end]?.by === first.by && p.messages[end]?.client === first.client) end++;
      // Reports of many agents, one after another, hide what people say as much as those of one.
      let far = i;
      for (let m = first; far < p.messages.length; m = p.messages[++far] as MessageShown) if (!folds(m) || m.author.kind !== "agent" || stays(m) || day(m.at) !== day(first.at) || (far > i && m.n === p.newFrom)) break;
      if (far - i >= MANY) {
        for (const m of p.messages.slice(i, far - FOLD)) hidden.set(m.id, first.id);
        count.set(first.id, far - FOLD - i);
        several.add(first.id);
        i = far;
        continue;
      }
      if (end - i > FOLD)
        for (const m of p.messages.slice(i, end - FOLD + 1)) {
          if (stays(m) || (p.newFrom !== null && m.n >= p.newFrom)) continue;
          hidden.set(m.id, first.id);
          count.set(first.id, (count.get(first.id) ?? 0) + 1);
        }
      i = end;
    }
    return { hidden, count, several };
  }, [p.messages, p.here, p.newFrom, p.me]);
  let above: MessageShown | undefined;
  return p.messages.map((m) => {
    const newDay = !above || day(above.at) !== day(m.at);
    const isNew = p.newFrom === m.n;
    const fold = folding.hidden.get(m.id);
    const folded = fold !== undefined && !unfolded.has(fold);
    const n = fold === m.id || (fold && folding.hidden.get(above?.id ?? "") !== fold) ? (folding.count.get(fold) ?? 0) : 0;
    const head = newDay || isNew || !sameVoice(above, m);
    above = folded ? undefined : m;
    if (folded) above = { ...m, by: "" };
    return (
      <Fragment key={m.id}>
        {newDay && (
          <p className="day">
            <span>{dayName(m.at)}</span>
          </p>
        )}
        {isNew && (
          <p className="new" role="separator">
            <span>{t("New")}</span>
          </p>
        )}
        {folded && n > 0 && fold && (
          <button type="button" className="chat-fold" data-n={m.n} onClick={() => setUnfolded(new Set([...unfolded, fold]))}>
            {folding.several.has(fold) ? <Bot aria-hidden="true" /> : <Avatar member={m.author} />}
            {folding.several.has(fold) ? plural(n, { one: "Show {n} earlier message from an agent", other: "Show {n} earlier messages from agents" }) : plural(n, { one: "Show {n} earlier post by {name}", other: "Show {n} earlier posts by {name}" }, { name: m.author.name })}
          </button>
        )}
        {!folded && <Message m={m} place={p.place} head={head} here={p.here === m.n} tab={m === last} />}
      </Fragment>
    );
  });
}

function Leaving(p: { w: Waiting; again: (reaches?: number) => void; edit: () => void; discard: () => void }) {
  const { w } = p;
  const me = useMembers().get(useMe() ?? "");
  const [slow, setSlow] = useState(false);
  useEffect(() => {
    const timer = setTimeout(() => setSlow(true), 1200);
    return () => clearTimeout(timer);
  }, []);
  return (
    <article className="message leaving" data-head="true" data-problem={Boolean(w.problem)} aria-label={w.problem ? t("Message that was not sent") : t("Message on its way")}>
      <div className="gutter">
        <Avatar member={me} large />
      </div>
      <div className="message-main">
        <p className="byline">
          <bdi className="author">{me?.name}</bdi>
          {!w.problem && slow && <span className="muted small">{t("Not sent yet. It will be, as soon as Plumbline can be reached.")}</span>}
        </p>
        <Said text={w.input.text} lines />
        {w.input.files.length > 0 && <p className="muted small">{plural(w.input.files.length, { one: "{n} file", other: "{n} files" })}</p>}
        {w.problem && (
          <div className="not-sent" role="alert">
            <p>
              <strong>{t("Not sent.")}</strong> {w.reaches ? plural(w.reaches, { one: "This reaches {n} person.", other: "This reaches {n} people." }) : w.problem}
            </p>
            <button type="button" className="button" onClick={() => p.again(w.reaches)}>
              <RotateCw aria-hidden="true" />
              {w.reaches ? plural(w.reaches, { one: "Send to {n} person", other: "Send to {n} people" }) : t("Send again")}
            </button>
            <button type="button" className="button" onClick={p.edit}>
              {t("Edit")}
            </button>
            <button type="button" className="button quiet" onClick={p.discard}>
              {t("Discard")}
            </button>
          </div>
        )}
      </div>
    </article>
  );
}

/** Keeps the end in view while it is, and the same message in view when earlier ones arrive. */
function useScroll(talk: Talk | undefined, inline: boolean) {
  const box = useRef<HTMLDivElement>(null);
  const inside = useRef<HTMLDivElement>(null);
  const atEnd = useRef(true);
  const [away, setAway] = useState(false);
  const height = useRef(0);
  const first = useRef<number | undefined>(undefined);
  const toEnd = () => {
    if (box.current) box.current.scrollTop = box.current.scrollHeight;
  };
  useEffect(() => {
    const e = box.current;
    if (!e || !inside.current || inline) return;
    const scroll = () => {
      atEnd.current = e.scrollHeight - e.scrollTop - e.clientHeight < 60;
      setAway(!atEnd.current);
    };
    const grow = new ResizeObserver(() => atEnd.current && toEnd());
    grow.observe(inside.current);
    grow.observe(e);
    e.addEventListener("scroll", scroll, { passive: true });
    return () => {
      grow.disconnect();
      e.removeEventListener("scroll", scroll);
    };
  }, [inline, talk === undefined]);
  const from = talk?.messages[0]?.n;
  useLayoutEffect(() => {
    const e = box.current;
    if (!e || inline) return;
    if (first.current !== undefined && from !== undefined && from < first.current) e.scrollTop += e.scrollHeight - height.current;
    first.current = from;
    height.current = e.scrollHeight;
  });
  return { box, inside, atEnd, away, toEnd };
}

/** Where the line "New" is, and telling the server what was read (CHAT-10). */
function useReading(talk: Talk | undefined, seeing: () => boolean, me: string | undefined, looking: boolean, away: boolean) {
  const [from, setFrom] = useState<number | null>(null);
  const upto = useRef<number | undefined>(undefined);
  /** Marked as unread by hand, so seeing it does not count until they come back. */
  const held = useRef(false);
  const about = talk?.about;
  const last = talk?.messages.at(-1)?.n ?? 0;
  useEffect(() => {
    if (!about || !talk) return;
    const before = upto.current;
    upto.current = about.upto;
    const unseen = () => {
      const m = talk.messages.find((m) => m.n > about.upto);
      if (m && m.by !== me) visits.set(about.id, about.upto);
      return m && m.by !== me ? m.n : null;
    };
    if (before === undefined) setFrom(unseen());
    else if (about.upto < before) {
      // They marked it as unread, unless an agent's answer took the place of its progress.
      const first = talk.messages.find((m) => m.n > about.upto);
      held.current = !first?.progress || first.progress.state === "working";
      setFrom(unseen());
    } else if (!seeing() && about.upto < last && (from === null || from <= about.upto)) setFrom(unseen());
    if (talk.messages.at(-1)?.by === me && before !== undefined && about.upto >= before && last > before) held.current = false;
    if (held.current || !seeing() || last <= about.upto) return;
    const timer = setTimeout(() => void call("chat.mark_read", { conversation: about.id, upto: last }).catch(() => undefined), 400);
    return () => clearTimeout(timer);
  }, [about?.id, about?.upto, last, me, looking, away]);
  return from;
}

/**
 * Whether what is added to a conversation is read out. A moment after it opened, because a screen reader
 * would otherwise read all that is there already.
 */
function useReadOut(conversation: string): "off" | "polite" {
  const [on, setOn] = useState("");
  useEffect(() => {
    const timer = setTimeout(() => setOn(conversation), 1000);
    return () => clearTimeout(timer);
  }, [conversation]);
  return on === conversation ? "polite" : "off";
}

function Typed(p: { talk: Talk; at?: number | null; inline: boolean; inThread: boolean; earlier: (n?: number) => Promise<void>; busy: boolean; autoFocus?: boolean; empty: ReactNode; join?: ReactNode }) {
  const { talk } = p;
  const { about, messages } = talk;
  const me = useMe();
  const name = useNames();
  const looking = useLooking();
  const wanted = p.at ?? null;
  const scroll = useScroll(talk, p.inline);
  const readOut = useReadOut(about.id);
  const newFrom = useReading(talk, () => looking && scroll.atEnd.current, me, looking, scroll.away);
  const out = useOutbox(about.id, messages, me);
  const [draftFor, setDraftFor] = useState<{ key: string; text: string } | null>(null);
  const arrived = useRef<number | null>(null);

  // Opens at the message an address names, or at what is new. Below something else, such as a ticket,
  // that comes first, so only an address leads to a message.
  useEffect(() => {
    const to = wanted ?? newFrom;
    if (!to || arrived.current === to || (p.inline && !wanted)) return;
    if (!messages.some((m) => m.n === to)) {
      if (talk.earlier && !p.busy) void p.earlier(to);
      return;
    }
    const e = scroll.inside.current?.querySelector(`[data-n="${to}"]`);
    if (!e || (arrived.current !== null && !wanted)) return;
    arrived.current = to;
    e.scrollIntoView({ block: wanted ? "center" : "nearest" });
  }, [wanted, newFrom, messages, p.busy]);

  const objects = [...new Set([...(talk.root ? [talk.root] : []), ...messages].flatMap((m) => (m.shows ? [m.shows] : (m.objects ?? []))))].slice(-100);
  const previews = useRead("chat.previews", { objects }, objects.length > 0);
  const known = useRef(new Map<string, Card | null>());
  previews.data?.cards.forEach((c, i) => objects[i] && known.current.set(objects[i], c ?? null));
  const cards = useMemo(() => new Map(known.current), [previews.data]);

  const place = useMemo(() => ({ canWrite: about.can_write, canManage: about.can_manage, inThread: p.inThread }), [about.can_write, about.can_manage, p.inThread]);
  const walk = (e: KeyboardEvent<HTMLElement>) => {
    const by = { ArrowUp: -1, k: -1, ArrowDown: 1, j: 1 }[e.key];
    const on = e.target as HTMLElement;
    if (!by || !on.matches(".message") || e.metaKey || e.ctrlKey || e.altKey) return;
    const all = [...(scroll.inside.current?.querySelectorAll<HTMLElement>(".message[data-n]") ?? [])];
    const next = all[all.indexOf(on) + by];
    if (!next) return;
    e.preventDefault();
    next.focus();
  };
  return (
    <Cards.Provider value={cards}>
      <div className="stream" ref={scroll.box} data-inline={p.inline} data-thread={p.inThread} {...(p.inline ? {} : { tabIndex: 0, role: "region", "aria-label": p.inThread ? t("Replies") : t("Messages") })}>
        <div ref={scroll.inside} onKeyDown={walk} role="log" aria-live={readOut} aria-label={p.inline ? t("Messages") : t("Messages in {place}", { place: about.name })}>
          {talk.root && p.inThread && (
            <div className="root">
              <Message m={talk.root} place={place} head tab={messages.length === 0} />
              <p className="day">
                <span>{messages.length ? plural(messages.length, { one: "{n} reply", other: "{n} replies" }) : t("No replies yet")}</span>
              </p>
            </div>
          )}
          {talk.earlier && (
            <button type="button" className="button quiet" aria-busy={p.busy} onClick={() => void p.earlier()}>
              {t("Show earlier messages")}
            </button>
          )}
          {messages.length === 0 && out.waiting.length === 0 && !talk.root && p.empty}
          <Lines messages={messages} place={place} newFrom={newFrom} here={wanted} me={me} />
          {out.waiting.map((w) => (
            <Leaving
              key={w.key}
              w={w}
              again={(reaches) => out.again(w.key, { ...w.input, ...(reaches ? { reaches } : {}) })}
              edit={() => setDraftFor({ key: w.key, text: w.input.text })}
              discard={() => out.discard(w.key)}
            />
          ))}
        </div>
      </div>
      <div className="writing">
        {scroll.away && (
          <button type="button" className="button to-end" onClick={scroll.toEnd}>
            <ArrowDown aria-hidden="true" />
            {about.upto < about.last ? plural(about.last - about.upto, { one: "{n} new message", other: "{n} new messages" }) : t("Newest")}
          </button>
        )}
        {out.remark && (
          <p className="remark small" role="status">
            {out.remark.cannot_read.length > 0 && t("{names} cannot read this place, so they were not told.", { names: list(out.remark.cannot_read.map(name)) })}{" "}
            {out.remark.unclear.length > 0 && t("Nobody was told by {names}: it fits several people or nobody.", { names: list(out.remark.unclear.map((x) => `@${x}`)) })}
            {about.channel?.kind === "direct" && out.remark.cannot_read.length > 0 && <NewDirect from={[...others(about.channel, me), ...out.remark.cannot_read]} label={t("Start a conversation with them")} />}
            <button type="button" className="button quiet" onClick={out.forget}>
              {t("Close")}
            </button>
          </p>
        )}
        {draftFor ? (
          <form
            className="chat-editing"
            onSubmit={(e) => {
              e.preventDefault();
              const w = out.waiting.find((x) => x.key === draftFor.key);
              if (w) {
                const { reaches: _, ...input } = w.input;
                out.again(w.key, { ...input, text: draftFor.text.trim() });
              }
              setDraftFor(null);
            }}
          >
            <textarea autoFocus dir="auto" aria-label={t("Edit the message that was not sent")} value={draftFor.text} onChange={(e) => setDraftFor({ ...draftFor, text: e.target.value })} />
            <div className="end">
              <button type="submit" className="button primary">
                {t("Send")}
              </button>
            </div>
          </form>
        ) : (
          (p.join ??
          (about.can_write ? (
            <Composer
              key={about.id}
              conversation={about.id}
              label={p.inThread ? t("Reply") : p.inline ? t("Write a comment") : t("Write to {place}", { place: about.name })}
              inThread={p.inThread && talk.root?.channel !== undefined && talk.root?.channel !== null}
              {...(p.autoFocus ? { autoFocus: true } : {})}
              onSend={(m) => {
                out.post(m);
                requestAnimationFrame(scroll.toEnd);
              }}
              onEditLast={() => {
                const mine = [...(scroll.inside.current?.querySelectorAll<HTMLElement>(".message[data-n]") ?? [])].findLast((e) => messages.some((m) => String(m.n) === e.dataset.n && m.by === me && !m.automatic && !m.deleted_by));
                mine?.focus();
                mine?.dispatchEvent(new globalThis.KeyboardEvent("keydown", { key: "e", bubbles: true }));
              }}
            />
          ) : (
            <p className="muted small cannot">{about.held ? fromServer(about.held) : about.channel?.archived ? t("This channel is archived, so nothing can be added.") : t("You can read this but not write here.")}</p>
          )))
        )}
        {about.can_write && !about.channel && <Hearing conversation={about.id} />}
      </div>
    </Cards.Provider>
  );
}

/** Which agents read what is written in the box above without being named (FAC-7). */
function Hearing(p: { conversation: string }) {
  const name = useNames();
  const { agents } = useRead("chat.hears", { conversation: p.conversation }).data ?? { agents: [] };
  const reads = agents.filter((a) => a.reads);
  const all = reads.length > 0 ? reads : agents;
  const names = [...new Set(all.map((a) => name(a.agent)))];
  if (names.length === 0) return null;
  const [n, who] = [names.length, { names: list(names) }];
  const last = Math.max(0, ...reads.map((a) => a.read_at ?? 0));
  return (
    <p className="hears small muted" role="status">
      {reads.length === 0
        ? all.some((a) => a.at_work)
          ? plural(n, { one: "{names} is at work, and reads this only if you name it.", other: "{names} are at work, and read this only if you name them." }, who)
          : p.conversation.startsWith("ticket:")
            ? plural(n, { one: "{names} is done here, and reads this if you name it or if this comes back to it.", other: "{names} are done here, and read this if you name them or if this comes back to them." }, who)
            : plural(n, { one: "{names} is done here, and reads this only if you name it.", other: "{names} are done here, and read this only if you name them." }, who)
        : reads.some((a) => a.unread > 0)
          ? plural(n, { one: "{names} has not read your last message yet.", other: "{names} have not all read your last message yet." }, who)
          : plural(n, { one: "{names} reads this too, unless you name someone.", other: "{names} read this too, unless you name someone." }, who)}
      {last > 0 && reads.every((a) => a.unread === 0) && <> {rich("Read your last message {when}.", { when: <Time key="when" at={last} /> })}</>}
    </p>
  );
}

/** A long way back: one block at a time, until they come back to the end. */
function Past(p: { conversation: string; n: number; last: number; onEnd: () => void }) {
  const [block, setBlock] = useState(blockOf(p.n));
  const read = useRead("chat.read", { conversation: p.conversation, block });
  const me = useMe();
  return (
    <Loaded read={read}>
      {(page) => (
        <>
          <div className="stream" tabIndex={0} role="region" aria-label={t("Messages")}>
            <div role="log" aria-label={t("Messages in {place}", { place: page.about.name })} ref={(e) => e?.querySelector(`[data-n="${p.n}"]`)?.scrollIntoView({ block: "center" })}>
              {page.earlier && (
                <button type="button" className="button quiet" onClick={() => setBlock(block - 1)}>
                  {t("Show earlier messages")}
                </button>
              )}
              <Lines messages={page.messages} place={{ canWrite: page.about.can_write, canManage: page.about.can_manage, inThread: false }} newFrom={null} here={p.n} me={me} />
              {block < blockOf(p.last) && (
                <button type="button" className="button quiet" onClick={() => setBlock(block + 1)}>
                  {t("Show later messages")}
                </button>
              )}
            </div>
          </div>
          <div className="writing">
            <button type="button" className="button" onClick={p.onEnd}>
              <ArrowDown aria-hidden="true" />
              {t("Go to the newest messages")}
            </button>
          </div>
        </>
      )}
    </Loaded>
  );
}

/** Any conversation: a channel, a thread, or the discussion of an object. */
export function Conversation(p: { conversation: string; /** The number of a message to show. */ at?: number | null; inline?: boolean; autoFocus?: boolean; empty?: ReactNode; join?: ReactNode }) {
  const { read, earlier, busy } = useTalk(p.conversation);
  const n = p.at ?? null;
  const [ended, setEnded] = useState<number | null>(null);
  return (
    <Loaded read={read}>
      {(talk) =>
        n && n !== ended && !isNear(n, talk.about.last) && !talk.messages.some((m) => m.n === n) ? (
          <Past conversation={p.conversation} n={n} last={talk.about.last} onEnd={() => setEnded(n)} />
        ) : (
          <Typed
            talk={talk}
            at={n}
            inline={p.inline ?? false}
            inThread={p.conversation.startsWith("thread:")}
            earlier={earlier}
            busy={busy}
            empty={p.empty ?? <Notice title={t("Nothing said yet")}><p>{t("Write the first message below.")}</p></Notice>}
            {...(p.autoFocus ? { autoFocus: true } : {})}
            {...(p.join ? { join: p.join } : {})}
          />
        )
      }
    </Loaded>
  );
}

/** The conversation of any object, on its page and wherever it is followed (CHAT-6). */
export function Discussion(p: { subject: string }) {
  const n = Number(new URLSearchParams(useLocation().search).get("n")) || null;
  // Under a question, one of the replies can be marked as its answer (CHAT-18).
  const topic = p.subject.startsWith("topic:") ? p.subject.slice("topic:".length) : undefined;
  const asked = useRead("questions.get", { question: topic ?? "" }, topic !== undefined).data;
  return (
    <div className="discussion">
      <Asking.Provider value={asked ?? null}>
        <Conversation conversation={p.subject} at={n} inline empty={false} />
      </Asking.Provider>
    </div>
  );
}
