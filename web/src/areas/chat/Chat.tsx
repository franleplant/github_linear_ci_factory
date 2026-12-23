import { Archive, ArrowLeft, AtSign, CalendarClock, Hash, Inbox, Lock, MessagesSquare, Plus, Search, Settings2, Vote, X } from "lucide-react";
import { type ReactNode, useState } from "react";
import { Link, NavLink, Navigate, Route, Routes, useLocation, useNavigate, useParams } from "react-router";
import { useAct, useRead } from "../../api/client";
import type { ChannelLine } from "../../api/ops.gen";
import { fullTime, plural, t } from "../../text";
import { Act, Avatar, CheckField, Dialog, FormButton, Loaded, Notice, Picker, RefusalText, TextField, Waiting, useCommand, useMembers, useNow } from "../../ui";
import { ChannelDetails } from "./Channel";
import { Conversation } from "./Conversation";
import { ChatSettings, MyStatus } from "./Settings";
import { Browse, CatchUp, DecisionPage, Decisions, Mentions, Pinned, Scheduled, SearchMessages, Threads, Unread } from "./Views";
import { useNarrow, useSnug } from "./parts";
import { useOutboxAtStart } from "./talk";
import "./chat.css";

function Line(p: { line: ChannelLine }) {
  const { line: l } = p;
  const other = l.with[0];
  const [one, two] = l.with;
  return (
    <NavLink to={`/chat/c/${l.channel.id}`} data-unread={l.unread > 0} data-muted={l.muted}>
      {l.channel.kind === "direct" ? <Avatar member={two ? undefined : (other ?? one)} /> : l.channel.kind === "private" ? <Lock aria-hidden="true" /> : <Hash aria-hidden="true" />}
      <bdi>{l.name}</bdi>
      {l.mentions > 0 ? (
        <span className="badge tabular" aria-hidden="true">
          {l.mentions}
        </span>
      ) : (
        l.unread > 0 && (
          <span className="count" aria-hidden="true">
            {l.unread}
          </span>
        )
      )}
      {l.unread > 0 && <span className="unseen">{plural(l.unread, { one: "{n} new message", other: "{n} new messages" })}</span>}
    </NavLink>
  );
}

function NewDirect() {
  const [open, setOpen] = useState(false);
  const [who, setWho] = useState<string[]>([]);
  const act = useAct("chat.open_direct");
  const go = useNavigate();
  const members = useMembers();
  const me = useRead("access.me", {}).data?.id;
  const show = () => {
    setWho([]);
    act.reset();
    setOpen(true);
  };
  useCommand({ id: "chat:direct", name: t("New direct message"), icon: <Plus aria-hidden="true" />, run: show });
  const others = [...members.values()].filter((m) => m.active && m.id !== me && !who.includes(m.id));
  return (
    <>
      <button type="button" className="icon-button" aria-label={t("New direct message")} title={t("New direct message")} onClick={show}>
        <Plus aria-hidden="true" />
      </button>
      <Dialog open={open} label={t("New direct message")} onClose={() => setOpen(false)}>
        <div className="dialog-body">
          {who.length > 0 && (
            <ul className="chat-chosen">
              {who.map((id) => (
                <li key={id}>
                  <Avatar member={members.get(id)} />
                  <bdi>{members.get(id)?.name}</bdi>
                  <button type="button" className="icon-button" aria-label={t("Remove {name}", { name: members.get(id)?.name ?? "" })} onClick={() => setWho(who.filter((x) => x !== id))}>
                    <X aria-hidden="true" />
                  </button>
                </li>
              ))}
            </ul>
          )}
          <Picker label={t("People and agents")} options={others.map((m) => ({ value: m.id, name: m.name, note: m.kind === "agent" ? t("Agent") : "" }))} onPick={(id) => setWho([...who, id])} />
          <RefusalText error={act.error} />
          <div className="end">
            <button
              type="button"
              className="button primary"
              disabled={who.length === 0}
              onClick={() =>
                act.mutate({ members: who }, {
                  onSuccess: (c) => {
                    setOpen(false);
                    void go(`/chat/c/${c.id}`);
                  },
                })
              }
            >
              {t("Open")}
            </button>
          </div>
        </div>
      </Dialog>
    </>
  );
}

function Sidebar(p: { narrow: boolean }) {
  const read = useRead("chat.overview", {});
  const later = useRead("chat.scheduled", {});
  const mine = useRead("decisions.list", { mine: true });
  const waiting = useOutboxAtStart().filter((w) => w.problem);
  const go = useNavigate();
  const views = (o: { threads: string[]; mentions: number; channels: ChannelLine[]; direct: ChannelLine[] }): [string, ReactNode, string, number][] => [
    ["/chat/unread", <Inbox key="i" aria-hidden="true" />, t("Unread"), 0],
    ["/chat/threads", <MessagesSquare key="i" aria-hidden="true" />, t("Threads"), o.threads.length],
    ["/chat/mentions", <AtSign key="i" aria-hidden="true" />, t("Mentions"), o.mentions],
    ["/chat/decisions", <Vote key="i" aria-hidden="true" />, t("Decisions"), mine.data?.items.length ?? 0],
    ["/chat/search", <Search key="i" aria-hidden="true" />, t("Search"), 0],
    ...((later.data?.messages.length ?? 0) > 0 ? [["/chat/scheduled", <CalendarClock key="i" aria-hidden="true" />, t("Scheduled"), later.data?.messages.length ?? 0] as [string, ReactNode, string, number]] : []),
  ];
  return (
    <div className="chat-side">
      {p.narrow && <h1>{t("Chat")}</h1>}
      <Loaded read={read}>
        {(o) => (
          <>
            {waiting.length > 0 && (
              <Link className="unsent" to={waiting[0]?.conversation.startsWith("channel:") ? `/chat/c/${waiting[0].conversation.slice(8)}` : waiting[0]?.conversation.startsWith("thread:") ? `/chat/t/${waiting[0].conversation.slice(7)}` : `/at/${waiting[0]?.conversation}`}>
                {plural(waiting.length, { one: "{n} message was not sent", other: "{n} messages were not sent" })}
              </Link>
            )}
            <nav aria-label={t("Views")}>
              {views(o).map(([to, icon, name, n]) => (
                <NavLink key={to} to={to} data-unread={n > 0}>
                  {icon}
                  <span>{name}</span>
                  {n > 0 && <span className="count">{n}</span>}
                </NavLink>
              ))}
            </nav>
            <nav aria-label={t("Channels")}>
              <header>
                <h2>{t("Channels")}</h2>
                <FormButton
                  op="chat.create_channel"
                  icon={<Plus aria-hidden="true" />}
                  submit={t("Create channel")}
                  input={(f) => ({ name: String(f.get("name")).replace(/^#/, "").trim(), purpose: String(f.get("purpose")), private: f.has("private") })}
                  onDone={(c) => void go(`/chat/c/${c.id}`)}
                >
                  <TextField name="name" label={t("Name")} hint={t("Lower case, with dashes for spaces: billing-help")} required autoFocus maxLength={80} />
                  <TextField name="purpose" label={t("What it is for")} />
                  <CheckField name="private" label={t("Private")} hint={t("Only those who are added can find it.")} />
                </FormButton>
              </header>
              {o.channels.map((l) => (
                <Line key={l.channel.id} line={l} />
              ))}
              <NavLink to="/chat/browse">
                <Search aria-hidden="true" />
                <span>{t("All channels")}</span>
              </NavLink>
            </nav>
            <nav aria-label={t("Direct messages")}>
              <header>
                <h2>{t("Direct messages")}</h2>
                <NewDirect />
              </header>
              {o.direct.map((l) => (
                <Line key={l.channel.id} line={l} />
              ))}
            </nav>
          </>
        )}
      </Loaded>
      <footer>
        <MyStatus />
        <NavLink to="/chat/settings" className="icon-button" aria-label={t("Chat settings")} title={t("Chat settings")}>
          <Settings2 aria-hidden="true" />
        </NavLink>
      </footer>
    </div>
  );
}

function Presences(p: { id: string }) {
  const read = useRead("chat.channel", { channel: p.id });
  const now = useNow();
  if (read.data?.channel.kind !== "direct") return null;
  return read.data.members
    .filter((m) => m.presence && (m.presence.text || m.presence.emoji || (m.presence.quiet && (m.presence.back_at ?? 0) > now)))
    .map((m) => (
      <span key={m.author.id} className="muted small" title={m.presence?.back_at ? t("Messages reach them again {time}", { time: fullTime(m.presence.back_at) }) : undefined}>
        {m.presence?.emoji} <bdi>{m.presence?.text}</bdi> {m.presence?.quiet && t("Off until {time}", { time: new Intl.DateTimeFormat(undefined, { weekday: "short", hour: "numeric", minute: "2-digit" }).format(m.presence.back_at ?? 0) })}
      </span>
    ));
}

/** A channel or direct conversation, and beside it a thread or what there is to know about it. */
function Channel() {
  const { id = "", message } = useParams();
  const narrow = useNarrow();
  const snug = useSnug();
  const go = useNavigate();
  const { search, pathname } = useLocation();
  const n = Number(new URLSearchParams(search).get("n")) || null;
  const panel = new URLSearchParams(search).get("show");
  const read = useRead("chat.channel", { channel: id });
  const back = `/chat/c/${id}`;
  const beside = message ?? panel;
  const main = (
    <Loaded read={read}>
      {(c) => (
        <section className="pane" aria-label={t("Conversation in {place}", { place: c.name })}>
          <header className="pane-head">
            {narrow && (
              <Link className="icon-button" to="/chat" aria-label={t("Back to all conversations")}>
                <ArrowLeft aria-hidden="true" className="flip" />
              </Link>
            )}
            <div>
              <h1>
                {c.channel.kind === "private" ? <Lock aria-label={t("Private")} /> : c.channel.kind === "public" ? <Hash aria-hidden="true" /> : null}
                <bdi>{c.name}</bdi>
                {c.channel.archived && <Archive aria-label={t("Archived")} />}
              </h1>
              {(c.channel.topic || c.channel.purpose) && (
                <p className="muted small topic" dir="auto">
                  {c.channel.topic || c.channel.purpose}
                </p>
              )}
              <Presences id={id} />
            </div>
            <nav className="pane-tools" aria-label={t("About this conversation")}>
              <Link className="button quiet" to={`${back}?show=catch-up`} aria-current={panel === "catch-up" ? "page" : undefined}>
                {t("Catch up")}
              </Link>
              <Link className="button quiet" to={`${back}?show=pinned`} aria-current={panel === "pinned" ? "page" : undefined}>
                {t("Pinned")}
              </Link>
              <Link className="button quiet" to={`${back}?show=details`} aria-current={panel === "details" ? "page" : undefined}>
                {c.channel.kind === "direct" ? t("Details") : plural(c.members.length, { one: "{n} member", other: "{n} members" })}
              </Link>
            </nav>
          </header>
          <Conversation
            key={id}
            conversation={`channel:${id}`}
            at={message ? null : n}
            {...(!c.joined && c.channel.kind === "public" && !c.channel.archived
              ? {
                  join: (
                    <div className="join">
                      <p>{t("You are looking at {channel}. Join it to write and to see what is new.", { channel: `#${c.name}` })}</p>
                      <Act op="chat.join_channel" input={{ channel: id }} primary />
                    </div>
                  ),
                }
              : {})}
            empty={
              <Notice title={c.channel.kind === "direct" ? t("Only you can see this") : t("The beginning of {channel}", { channel: `#${c.name}` })}>
                <p>{c.channel.kind === "direct" ? t("What is written here is seen by the people in it and nobody else.") : c.channel.purpose ? <bdi>{c.channel.purpose}</bdi> : t("Write the first message below.")}</p>
              </Notice>
            }
          />
        </section>
      )}
    </Loaded>
  );
  if (!beside) return main;
  const side = (
    <section className="pane beside" aria-label={message ? t("Thread") : t("About this conversation")}>
      <header className="pane-head">
        {snug ? (
          <Link className="icon-button" to={back} aria-label={t("Back to the conversation")}>
            <ArrowLeft aria-hidden="true" className="flip" />
          </Link>
        ) : null}
        <div>{snug ? <h1>{title(message, panel)}</h1> : <h2>{title(message, panel)}</h2>}</div>
        {message && <Follow conversation={`thread:${message}`} />}
        {!snug && (
          <Link className="icon-button" to={back} aria-label={t("Close")}>
            <X aria-hidden="true" />
          </Link>
        )}
      </header>
      {message ? (
        <Conversation key={message} conversation={`thread:${message}`} at={n} autoFocus={!narrow} empty={null} />
      ) : (
        <div className="scrolls" tabIndex={0} role="region" aria-label={title(message, panel)}>
          {panel === "pinned" ? <Pinned conversation={`channel:${id}`} /> : panel === "catch-up" ? <CatchUp conversation={`channel:${id}`} /> : <ChannelDetails id={id} onGone={() => void go("/chat")} />}
        </div>
      )}
    </section>
  );
  return snug ? (
    side
  ) : (
    <div className="two" key={pathname.split("/")[3]}>
      {main}
      {side}
    </div>
  );
}
const title = (message: string | undefined, panel: string | null): string =>
  message ? t("Thread") : panel === "pinned" ? t("Pinned") : panel === "catch-up" ? t("Catch up") : t("Details");

function Follow(p: { conversation: string }) {
  // The conversation itself is read beside this, under the same name, so this asks for nothing more.
  const read = useRead("chat.unread", { threads_only: true });
  const follows = read.data?.conversations.some((c) => c.about.id === p.conversation);
  return follows ? <Act op="chat.follow" input={{ conversation: p.conversation, follow: false }} label={t("Stop following")} /> : null;
}

/** A thread on its own: one that is in no channel, or opened from elsewhere. */
function Alone() {
  const { message = "" } = useParams();
  const { search } = useLocation();
  return (
    <section className="pane" aria-label={t("Thread")}>
      <header className="pane-head">
        <Link className="icon-button" to="/chat/threads" aria-label={t("Back to threads")}>
          <ArrowLeft aria-hidden="true" className="flip" />
        </Link>
        <div>
          <h1>{t("Thread")}</h1>
        </div>
      </header>
      <Conversation key={message} conversation={`thread:${message}`} at={Number(new URLSearchParams(search).get("n")) || null} empty={null} />
    </section>
  );
}

/** The permanent address of a message: its place in its conversation. */
function ToMessage() {
  const { id = "" } = useParams();
  const read = useRead("chat.get", { message: id });
  return (
    <Loaded read={read}>
      {({ message: m }) => {
        const [kind, of = ""] = m.conversation.split(":");
        const place = kind === "channel" ? `/chat/c/${of}` : kind === "thread" ? (m.channel ? `/chat/c/${m.channel}/t/${of}` : `/chat/t/${of}`) : `/at/${m.conversation}`;
        return (
          <>
            <Navigate to={`${place}?n=${m.n}`} replace />
            <Waiting />
          </>
        );
      }}
    </Loaded>
  );
}

export function Chat() {
  const narrow = useNarrow();
  const home = /^\/chat\/?$/.test(useLocation().pathname);
  return (
    <div className="chat">
      {(!narrow || home) && <Sidebar narrow={narrow} />}
      {(!narrow || !home) && (
        <div className="chat-main">
          <Routes>
            <Route path="c/:id" element={<Channel />} />
            <Route path="c/:id/t/:message" element={<Channel />} />
            <Route path="t/:message" element={<Alone />} />
            <Route path="m/:id" element={<ToMessage />} />
            <Route path="d/:id" element={<DecisionPage />} />
            <Route path="threads" element={<Threads />} />
            <Route path="mentions" element={<Mentions />} />
            <Route path="decisions" element={<Decisions />} />
            <Route path="search" element={<SearchMessages />} />
            <Route path="scheduled" element={<Scheduled />} />
            <Route path="browse" element={<Browse />} />
            <Route path="settings/*" element={<ChatSettings />} />
            <Route path="*" element={<Unread />} />
          </Routes>
        </div>
      )}
    </div>
  );
}
