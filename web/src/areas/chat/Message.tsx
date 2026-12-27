import { CornerDownRight, FileText, Lock, MessageSquare, Pin, Smile } from "lucide-react";
import { Fragment, type KeyboardEvent, type ReactNode, createContext, memo, useContext, useState } from "react";
import { Button, Dialog as Box, DialogTrigger, Popover } from "react-aria-components";
import { Link, useNavigate } from "react-router";
import { Refused, fileUrl, useAll, useStart } from "../../api/client";
import type { Card, OpName, Ops, MessageShown } from "../../api/ops.gen";
import { clock, number, plural, rich, t } from "../../text";
import { EVERYONE, Asked, Avatar, Named, NamesLead, type Choice, Dialog, Emoji, Form, Menu, Preview, Reference, RefusalText, Said, SaveDialog, SelectField, StatusMark, Tag, TextField, Time, type Tone, copyLink, prefs, toast, useEmoji, useKinds, useNames, yoursFirst } from "../../ui";
import { Correct } from "../agents/Corrections";
import { AskDecision, DecisionCard } from "./Decision";
import { HiddenNote, useModeration } from "../moderation/parts";
import { EMOJI, QUICK } from "./emoji";
import { excerpt } from "./parts";
import { useMe, useReact } from "./talk";

/** Carries out something from a menu or a small button, and says so if it was refused. */
export function useDo() {
  const start = useStart();
  return <O extends OpName>(op: O, input: Ops[O]["input"], done?: string): void =>
    void start(op, input)
      .then(() => done && toast({ text: done }))
      .catch((e: Refused) => toast({ text: e.message, problem: true }));
}

/** Posted by a workflow, or by a program for a person, and not written by a person or agent (CHAT-14). */
export const posted = (m: MessageShown): boolean => Boolean(m.workflow) || (m.automatic && Boolean(m.client) && m.author.kind === "person");

/** Where the thread under a message is. */
export const threadPath = (m: Pick<MessageShown, "id" | "channel" | "shows">): string =>
  m.shows ? `/at/${m.shows}` : m.channel ? `/chat/c/${m.channel}/t/${m.id}` : `/chat/t/${m.id}`;

const tones: Record<Card["tone"], [Tone | undefined, "half" | "paused" | "done" | "failed" | "empty"]> = {
  waiting: ["wait", "paused"],
  active: ["active", "half"],
  done: ["good", "done"],
  failed: ["bad", "failed"],
  off: [undefined, "empty"],
};

/** The current state of a linked object, and what can be done with it from here (CHAT-5). */
export function LiveCard(p: { card: Card }) {
  const { card } = p;
  const start = useStart();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<Refused | null>(null);
  const [tone, mark] = tones[card.tone];
  const run = (op: string, input: unknown) => {
    setBusy(true);
    setError(null);
    start(op as OpName, input as never)
      .catch((e: Refused) => setError(e))
      .finally(() => setBusy(false));
  };
  return (
    <div className="live-card">
      <span className="muted small">{t(card.kind)}</span>
      <Link to={card.path} dir="auto">
        {card.title}
      </Link>
      <StatusMark mark={mark} {...(tone ? { tone } : {})}>
        <span dir="auto">{card.state}</span>
      </StatusMark>
      {card.actions.length > 0 && (
        <span className="live-actions">
          {card.actions.map((a) => (
            <button key={a.label} type="button" className="button" aria-disabled={busy} onClick={() => !busy && run(a.op, a.input)}>
              <span dir="auto">{a.label}</span>
            </button>
          ))}
        </span>
      )}
      <RefusalText error={error} />
    </div>
  );
}
/** The previews of everything linked in a conversation, read together. */
export const Cards = createContext<Map<string, Card | null>>(new Map());

/** Picks an emoji: the usual ones, the organization's own, or any other by typing it. */
export function EmojiPicker(p: { label: string; children: ReactNode; className?: string; offTab?: boolean; onPick: (emoji: string) => void }) {
  const [find, setFind] = useState("");
  const own = [...useEmoji().keys()].map((name): [string, string] => [`:${name}:`, name]);
  const typed = /\p{Extended_Pictographic}/u.test(find) ? [[find.trim(), find.trim()] as [string, string]] : [];
  const shown = [...own, ...EMOJI].filter(([, name]) => name.toLowerCase().includes(find.toLowerCase()));
  return (
    <DialogTrigger onOpenChange={() => setFind("")}>
      <Button excludeFromTabOrder={p.offTab ?? false} className={p.className ?? "icon-button"} aria-label={p.label}>
        {p.children}
      </Button>
      <Popover className="popover" placement="top end">
        <Box className="emoji-picker" aria-label={p.label}>
          {({ close }) => (
            <>
              <input type="text" autoFocus aria-label={t("Find an emoji")} placeholder={t("Find an emoji, or paste one")} value={find} onChange={(e) => setFind(e.target.value)} dir="auto" />
              <div>
                {[...typed, ...shown].map(([emoji, name]) => (
                  <button
                    key={emoji}
                    type="button"
                    className="icon-button"
                    aria-label={name}
                    title={name}
                    onClick={() => {
                      p.onPick(emoji);
                      close();
                    }}
                  >
                    <Emoji of={emoji} />
                  </button>
                ))}
              </div>
              {typed.length + shown.length === 0 && <p className="nothing">{t("Nothing matches.")}</p>}
            </>
          )}
        </Box>
      </Popover>
    </DialogTrigger>
  );
}

function Files(p: { m: MessageShown }) {
  return (
    <div className="files">
      {p.m.attached?.map((f) =>
        f.media.startsWith("image/") ? (
          <a key={f.id} href={fileUrl(f.id)} target="_blank" rel="noreferrer">
            <img src={fileUrl(f.id)} alt={f.name} loading="lazy" />
          </a>
        ) : f.media.startsWith("video/") ? (
          <video key={f.id} src={fileUrl(f.id)} controls preload="metadata" aria-label={f.name} />
        ) : (
          <a key={f.id} className="chat-file" href={fileUrl(f.id)} download={f.name}>
            <FileText aria-hidden="true" />
            <bdi>{f.name}</bdi>
            <span className="muted small tabular">{size(f.size)}</span>
          </a>
        ),
      )}
    </div>
  );
}
function size(bytes: number): string {
  const [n, unit] = bytes < 1000 ? [bytes, "byte"] : bytes < 1e6 ? [bytes / 1000, "kilobyte"] : [bytes / 1e6, "megabyte"];
  return number(n, { style: "unit", unit, maximumFractionDigits: n < 10 ? 1 : 0 });
}

function Reactions(p: { m: MessageShown }) {
  const react = useReact();
  const { m } = p;
  if (m.reactions.length === 0) return null;
  return (
    <div className="reactions">
      {m.reactions.map((r) => (
        <button
          key={r.emoji}
          type="button"
          aria-pressed={r.mine}
          aria-label={t("{emoji} {n}, {names}", { emoji: r.emoji, n: r.count, names: r.names.join(", ") })}
          title={t("From {names}", { names: r.names.join(", ") })}
          onClick={() => void react(m.id, r.emoji, !r.mine)}
        >
          <Emoji of={r.emoji} /> <span className="tabular">{r.count}</span>
        </button>
      ))}
      <EmojiPicker label={t("Add a reaction")} className="add" onPick={(emoji) => void react(m.id, emoji, true)}>
        <Smile aria-hidden="true" />
      </EmojiPicker>
    </div>
  );
}

const states = {
  working: ["half", "active", t("Working")],
  done: ["done", "good", t("Done")],
  failed: ["failed", "bad", t("Failed")],
} as const;

/** What a message says: its text, files, decision, and what it links to. */
export function Content(p: { m: MessageShown }) {
  const seesRuns = useKinds().some((k) => k.kind === "run");
  const { m } = p;
  const cards = useContext(Cards);
  if (m.deleted_by)
    return <p className="muted chat-gone">{m.deleted_by === m.by ? t("This message was deleted by whoever wrote it.") : t("This message was removed by someone who manages this place.")}</p>;
  if (m.private)
    return (
      <p className="muted chat-gone">
        <Lock aria-hidden="true" /> {t("A private conversation is linked here. You need access to what it is about to read it.")}
      </p>
    );
  // Whoever wrote it and those who manage the place still have its words.
  if (m.hidden && !m.text && !m.decision) return <HiddenNote hidden={m.hidden} />;
  const text = m.original?.text ?? m.text;
  const linked = (m.shows ? [m.shows] : (m.objects ?? [])).filter((o) => !m.became?.includes(o)).slice(0, 5);
  const progress = m.progress && states[m.progress.state];
  return (
    <>
      {m.hidden && <HiddenNote hidden={m.hidden} />}
      {m.repeats && (
        <Link className="muted small" to={`/chat/m/${m.repeats}`}>
          {t("Replied in a thread, and here")}
        </Link>
      )}
      {m.part && (
        <Link className="muted small" to={`/at/${m.part}`}>
          {t("About a part of this")}
        </Link>
      )}
      {m.decision ? <DecisionCard id={m.decision} /> : text && <Said text={text} lines />}
      {progress && (
        <StatusMark mark={progress[0]} tone={progress[1]}>
          <span dir="auto">{m.progress?.note || progress[2]}</span>
        </StatusMark>
      )}
      {progress && m.run && seesRuns && (
        <Link className="small" to={`/at/run:${m.run}`}>
          {t("See the work")}
        </Link>
      )}
      {m.attached && <Files m={m} />}
      {linked.map((o) => {
        const card = cards.get(o);
        if (card === undefined) return null;
        if (card)
          return (
            <Fragment key={o}>
              <LiveCard card={card} />
              <Preview subject={o} />
            </Fragment>
          );
        return (
          <p key={o} className="muted small chat-gone">
            <Lock aria-hidden="true" /> {t("Something private is linked here.")}
          </p>
        );
      })}
      {(m.became?.length ?? 0) > 0 && (
        <p className="became small finger">
          <CornerDownRight aria-hidden="true" className="flip" />
          <span className="muted">{t("Became")}</span>
          {m.became?.map((o) => (
            <Reference key={o} subject={o} />
          ))}
        </p>
      )}
    </>
  );
}

/** Who wrote it, on whose behalf, and with what (ACC-4, ACC-11, CHAT-14). */
export function Byline(p: { m: MessageShown }) {
  const { m } = p;
  const asked = useAll("access.members", EVERYONE, Boolean(m.asked_by)).data?.items.find((x) => x.id === m.asked_by);
  return (
    <>
      <Named member={{ id: m.by, kind: m.author.kind === "agent" ? "agent" : "person" }}>
        <bdi className="author">{m.author.name}</bdi>
      </Named>
      {m.author.kind === "agent" && <Tag>{t("Agent")}</Tag>}
      {m.workflow && <Tag>{t("Workflow")}</Tag>}
      {posted(m) && m.client_name && <span className="muted small">{rich("with {program}", { program: <bdi key="p">{m.client_name}</bdi> })}</span>}
      {asked && asked.id !== m.by && <span className="muted small">{rich("for {person}", { person: <bdi key="p">{asked.name}</bdi> })}</span>}
      {m.urgent && <Tag tone="wait">{t("Urgent")}</Tag>}
      {m.origin.untrusted && <Tag tone="wait">{t("Untrusted")}</Tag>}
    </>
  );
}

/** A ticket or a document made from what was said (CHAT-7). */
function Make(p: { m: MessageShown; what: "ticket" | "document"; onClose: () => void }) {
  const teams = useAll("access.teams", {});
  const go = useNavigate();
  const name = useNames();
  const options = yoursFirst(teams.data?.items ?? []).map((x) => ({ value: x.scope.slice("team:".length), name: x.name }));
  const last = prefs().team;
  const title = excerpt(p.m.text.replace(/@member:([\w-]+)/g, (_, m: string) => name(m)), 120);
  const replies = p.m.thread?.replies ?? 0;
  const ticket = p.what === "ticket";
  return (
    <Form
      op={ticket ? "chat.make_ticket" : "chat.make_document"}
      input={(f) => ({ message: p.m.id, team: String(f.get("team")), title: String(f.get("title")) || null, with_thread: f.has("thread") })}
      submit={ticket ? t("Make ticket") : t("Make document")}
      onCancel={p.onClose}
      onDone={(m) => {
        p.onClose();
        const made = m.became?.at(-1);
        if (made) toast({ text: ticket ? t("Ticket made. The message links to it.") : t("Document made. The message links to it.") });
        else void go(`/chat/m/${m.id}`);
      }}
    >
      <TextField name="title" label={t("Title")} defaultValue={title} maxLength={ticket ? 500 : 200} autoFocus />
      <SelectField key={options.length} name="team" label={t("Team")} options={options} {...(options.some((o) => o.value === last) ? { defaultValue: last } : {})} />
      {replies > 0 && (
        <div className="check">
          <input type="checkbox" id="with-thread" name="thread" defaultChecked />
          <label htmlFor="with-thread">{plural(replies, { one: "Include the reply", other: "Include all {n} replies" })}</label>
        </div>
      )}
      <p className="muted small">{t("What was written is copied, so everyone who can see the team can then read it.")}</p>
    </Form>
  );
}

function Edit(p: { m: MessageShown; onClose: () => void }) {
  const start = useStart();
  const [text, setText] = useState(p.m.text);
  const [error, setError] = useState<Refused | null>(null);
  const save = (reaches?: number) =>
    start("chat.edit", { message: p.m.id, text, ...(reaches ? { reaches } : {}) }).then(p.onClose, (e: Refused) => setError(e));
  const reaches = (error?.refusal.detail as { reaches?: number } | undefined)?.reaches;
  return (
    <form
      className="chat-editing"
      onSubmit={(e) => {
        e.preventDefault();
        void save(reaches);
      }}
    >
      <textarea
        autoFocus
        dir="auto"
        aria-label={t("Edit message")}
        value={text}
        onFocus={(e) => e.target.setSelectionRange(text.length, text.length)}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => {
          e.stopPropagation();
          if (e.key === "Escape") p.onClose();
          if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
            e.preventDefault();
            void save(reaches);
          }
        }}
      />
      <RefusalText error={error} />
      <div className="end">
        <button type="button" className="button" onClick={p.onClose}>
          {t("Keep as it was")}
        </button>
        <button type="submit" className="button primary">
          {reaches ? plural(reaches, { one: "Send to {n} person", other: "Send to {n} people" }) : t("Save")}
        </button>
      </div>
    </form>
  );
}

/** The question that a conversation is about, if it is about one. */
export const Asking = createContext<Ops["questions.get"]["output"] | null>(null);

export type Place = { canWrite: boolean; canManage: boolean; inThread: boolean };

/**
 * One message in its conversation. Without `head`, it continues the one above it. It is drawn again
 * only when it is another one, and not whenever anything arrives (QUAL-1).
 */
export const Message = memo(function Message(p: { m: MessageShown; place: Place; head: boolean; here?: boolean; tab: boolean }) {
  const { m, place } = p;
  const act = useDo();
  const react = useReact();
  const go = useNavigate();
  const me = useMe();
  const [doing, setDoing] = useState<"edit" | "delete" | "ticket" | "document" | "decision" | "correct" | "save" | null>(null);
  const close = () => setDoing(null);
  const mine = m.by === me && !m.automatic;
  const alive = !m.deleted_by && !m.private;
  const asked = useContext(Asking);
  const isAnswer = asked?.answer?.message === m.id;
  const canAnswer = asked?.can_change && asked.kind === "question" && !asked.closed && m.id !== asked.message && !place.inThread;
  const thread = place.inThread || m.repeats ? undefined : threadPath(m);
  const order = useModeration({ on: `message:${m.id}`, by: m.by, mine: m.by === me, manages: place.canManage, hidden: Boolean(m.hidden), place: m.place });
  const choices: Choice[] = alive
    ? [
        ...(canAnswer
          ? [
              {
                name: isAnswer ? t("Not the answer any more") : t("Mark as the answer"),
                run: () => act("questions.mark_answer", { question: asked.id, message: isAnswer ? null : m.id }),
              },
            ]
          : []),
        ...(thread ? [{ name: t("Reply in thread"), run: () => void go(thread) }] : []),
        ...(place.canWrite && !m.shows ? [{ name: t("Make a ticket"), run: () => setDoing("ticket") }] : []),
        ...(place.canWrite && !m.shows ? [{ name: t("Make a document"), run: () => setDoing("document") }] : []),
        ...(place.canWrite && !m.shows ? [{ name: t("Ask for a decision"), run: () => setDoing("decision") }] : []),
        ...(m.author.kind === "agent" && !m.workflow ? [{ name: t("Correct for good"), run: () => setDoing("correct") }] : []),
        ...(place.canWrite ? [{ name: m.pinned ? t("Unpin") : t("Pin"), run: () => act("chat.pin", { message: m.id, pinned: !m.pinned }) }] : []),
        { name: t("Mark as unread from here"), run: () => act("chat.mark_unread", { message: m.id }) },
        { name: t("Save for later"), run: () => setDoing("save") },
        { name: t("Copy link"), run: () => void copyLink(`message:${m.id}`) },
        ...(mine && !m.decision && !m.shows ? [{ name: t("Edit message"), run: () => setDoing("edit") }] : []),
        ...order.choices,
        ...(m.by === me || place.canManage ? [{ name: t("Delete message"), run: () => setDoing("delete") }] : []),
      ]
    : [{ name: t("Copy link"), run: () => void copyLink(`message:${m.id}`) }];
  // The buttons of a message are beside it with the right arrow, so that Tab does not have to pass
  // six of them for every message.
  const keys = (e: KeyboardEvent<HTMLElement>) => {
    const buttons = [...e.currentTarget.querySelectorAll<HTMLElement>(":scope > .chat-tools :is(button, a)")].filter((b) => b.checkVisibility());
    const at = buttons.indexOf(e.target as HTMLElement);
    const rtl = document.documentElement.dir === "rtl";
    if ((at >= 0 || e.target === e.currentTarget) && (e.key === "ArrowRight" || e.key === "ArrowLeft")) {
      const next = at + ((e.key === "ArrowRight") !== rtl ? 1 : -1);
      (next < 0 ? e.currentTarget : buttons[Math.min(next, buttons.length - 1)])?.focus();
      e.preventDefault();
      return;
    }
    if (at >= 0 && e.key === "Escape") return e.currentTarget.focus();
    if (e.target !== e.currentTarget || e.metaKey || e.ctrlKey || e.altKey) return;
    if (e.key === "r" && thread) void go(thread);
    else if (e.key === "e" && mine && alive) setDoing("edit");
    else return;
    e.preventDefault();
    e.stopPropagation();
  };
  return (
    <article
      className="message"
      data-n={m.n}
      data-head={p.head}
      data-here={p.here}
      data-auto={posted(m)}
      aria-label={t("{name}, {time}", { name: m.author.name, time: clock(m.at) })}
      aria-description={p.tab ? t("Up and down go through messages, right to what can be done with one.") : undefined}
      tabIndex={p.tab ? 0 : -1}
      onKeyDown={keys}
    >
      <div className="gutter">
        {p.head ? <Avatar member={m.author} large /> : <Time at={m.at} style="clock" />}
      </div>
      <div className="message-main">
        {p.head && (
          <p className="byline">
            <NamesLead value>
              <Byline m={m} />
            </NamesLead>
            <Link className="when" to={`/chat/m/${m.id}`}>
              <Time at={m.at} style="clock" />
            </Link>
            {isAnswer && <Tag>{t("Answer")}</Tag>}
            {m.pinned && <Pin className="muted" aria-label={t("Pinned")} />}
          </p>
        )}
        {doing === "edit" ? <Edit m={m} onClose={close} /> : <Content m={m} />}
        {m.edited_at && !m.deleted_by && <span className="muted small edited">{t("edited")}</span>}
        <Reactions m={m} />
        {m.thread && thread && (
          <Link className="chat-replies" to={thread}>
            {m.thread.lately.map((a) => (
              <Avatar key={a.id} member={a} />
            ))}
            <strong>{plural(m.thread.replies, { one: "{n} reply", other: "{n} replies" })}</strong>
            <span className="muted small">
              <Time at={m.thread.last_at} />
            </span>
          </Link>
        )}
      </div>
      <div className="chat-tools">
        {alive && place.canWrite && (
          <>
            {QUICK.map((e) => (
              <button key={e} type="button" tabIndex={-1} className="icon-button quick" aria-label={t("React with {emoji}", { emoji: e })} onClick={() => void react(m.id, e, !m.reactions.some((r) => r.mine && r.emoji === e))}>
                {e}
              </button>
            ))}
            <EmojiPicker offTab label={t("Another reaction")} className="icon-button quick" onPick={(emoji) => void react(m.id, emoji, true)}>
              <Smile aria-hidden="true" />
            </EmojiPicker>
          </>
        )}
        {alive && thread && (
          <Link tabIndex={-1} className="icon-button quick" to={thread} aria-label={t("Reply in thread")} title={t("Reply in thread")}>
            <MessageSquare aria-hidden="true" />
          </Link>
        )}
        <Menu offTab label={t("More for this message")} choices={choices} />
      </div>
      {order.dialogs}
      {doing === "delete" && <Asked op="chat.delete" input={{ message: m.id }} done={t("Message deleted")} onClose={close} />}
      <SaveDialog subject={`message:${m.id}`} open={doing === "save"} onClose={close} />
      <Dialog open={doing === "ticket"} label={t("Make a ticket")} onClose={close}>
        <Make m={m} what="ticket" onClose={close} />
      </Dialog>
      <Dialog open={doing === "document"} label={t("Make a document")} onClose={close}>
        <Make m={m} what="document" onClose={close} />
      </Dialog>
      <Dialog open={doing === "decision"} label={t("Ask for a decision")} onClose={close} wide>
        <AskDecision conversation={m.conversation} from={m} onClose={close} />
      </Dialog>
      <Dialog open={doing === "correct"} label={t("Correct for good")} onClose={close}>
        <Correct about={`message:${m.id}`} onClose={close} />
      </Dialog>
    </article>
  );
});

/** A message away from its conversation: in search, mentions and links. */
export function Excerpt(p: { m: MessageShown; place?: string; note?: ReactNode; actions?: ReactNode; /** It goes on from the one above, by the same author. */ on?: boolean }) {
  const { m } = p;
  return (
    <li className="excerpt" data-on={p.on}>
      {p.on ? <span /> : <Avatar member={m.author} large />}
      <div className="message-main">
        {!p.on && (
          <p className="byline">
            <Byline m={m} />
            <Link className="when" to={`/chat/m/${m.id}`}>
              {p.place ? rich("in {place}, {time}", { place: <bdi key="p">{p.place}</bdi>, time: <Time key="t" at={m.at} /> }) : <Time at={m.at} />}
            </Link>
            {p.note}
          </p>
        )}
        <Content m={m} />
      </div>
      {p.actions}
    </li>
  );
}
