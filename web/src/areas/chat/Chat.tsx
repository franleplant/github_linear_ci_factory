import { Archive, ArrowLeft, AtSign, CalendarClock, Hash, Inbox, Lock, MessagesSquare, Plus, Search, Settings2, Users, Vote, X } from "lucide-react";
import type { ReactNode } from "react";
import { Link, NavLink, Navigate, Route, Routes, useLocation, useNavigate, useParams } from "react-router";
import { useAll, useRead } from "../../api/client";
import type { ChannelLine, ChannelSection } from "../../api/ops.gen";
import { fullTime, moment, plural, t } from "../../text";
import { Act, Avatar, CheckField, FormButton, Loaded, Notice, TextField, Waiting, useNow } from "../../ui";
import { Elsewhere, SharedMark } from "./Sharing";
import { ChannelDetails } from "./Channel";
import { Conversation } from "./Conversation";
import { AnsweredFor, NewDirect, Over } from "./Direct";
import { ChatSettings, MyStatus } from "./Settings";
import { Browse, Group, LineMenu } from "./Order";
import { CatchUp, DecisionPage, Decisions, Mentions, Pinned, Scheduled, SearchMessages, Threads, Unread } from "./Views";
import { useMedia, useNarrow, useSnug } from "./parts";
import { useOutboxAtStart } from "./talk";
import "./chat.css";

function Line(p: { line: ChannelLine; sections: ChannelSection[] }) {
  const { line: l } = p;
  const [one, two] = l.with;
  return (
    <div className="chat-line">
    <NavLink to={`/chat/c/${l.channel.id}`} data-unread={l.unread > 0} data-muted={l.muted}>
      {l.channel.kind === "direct" ? two ? <Users aria-hidden="true" /> : <Avatar member={one} /> : l.channel.kind === "private" ? <Lock aria-hidden="true" /> : <Hash aria-hidden="true" />}
      <bdi>{l.name}</bdi>
      {l.channel.over && <span className="muted small">{t("Ended")}</span>}
      {/* A number is always for the reader. That something else is new shows in the weight of the name. */}
      {l.mentions > 0 && (
        <span className="chat-badge tabular" aria-hidden="true">
          {l.mentions}
        </span>
      )}
      {l.unread > 0 && <span className="unseen">{plural(l.unread, { one: "{n} new message", other: "{n} new messages" })}</span>}
      {l.mentions > 0 && <span className="unseen">{plural(l.mentions, { one: "{n} for you", other: "{n} for you" })}</span>}
    </NavLink>
    <LineMenu line={l} sections={p.sections} />
    </div>
  );
}

function Sidebar(p: { narrow: boolean }) {
  const read = useRead("chat.overview", {});
  const later = useRead("chat.scheduled", {});
  const mine = useAll("decisions.list", { mine: true });
  const me = useRead("access.me", {}).data?.id;
  const own = (l: ChannelLine) => me === undefined || !l.channel.between || l.channel.between.includes(me);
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
      <div className="chat-lists">
        {p.narrow && <h1>{t("Chat")}</h1>}
        <Loaded read={read}>
          {(o) => {
            const all = [...o.channels, ...o.direct];
            const favorites = all.filter((l) => l.favorite);
            // Each is in one place only, so that nothing new is counted twice.
            const loose = (l: ChannelLine) => !l.favorite && !l.section;
            const old = o.channels.filter((l) => l.unread_since).length;
            const line = (l: ChannelLine) => <Line key={l.channel.id} line={l} sections={o.sections} />;
            return (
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
              {favorites.length > 0 && <Group id="favorites" name={t("Favorites")} lines={favorites} sections={o.sections} line={line} />}
              {o.sections.map((s) => (
                <Group key={s.id} id={s.id} name={s.name} lines={all.filter((l) => l.section === s.id && !l.favorite)} section={s} sections={o.sections} line={line} />
              ))}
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
                {o.channels.filter(loose).map(line)}
                <NavLink to="/chat/browse">
                  <Search aria-hidden="true" />
                  <span>{t("All channels")}</span>
                </NavLink>
                {old > 0 && (
                  <Link className="small" to="/chat/browse?view=mine">
                    {plural(old, { one: "{n} channel you no longer read", other: "{n} channels you no longer read" })}
                  </Link>
                )}
              </nav>
              <Elsewhere />
              <nav aria-label={t("Direct messages")}>
                <header>
                  <h2>{t("Direct messages")}</h2>
                  <NewDirect />
                </header>
                {o.direct.filter((l) => own(l) && loose(l)).map(line)}
              </nav>
              {/* Someone who answers for agents can read what those tell each other. It is not written to them. */}
              {!o.direct.every(own) && (
                <nav aria-label={t("Between your agents")}>
                  <header>
                    <h2>{t("Between your agents")}</h2>
                  </header>
                  {o.direct.filter((l) => !own(l) && loose(l)).map(line)}
                </nav>
              )}
            </>
            );
          }}
        </Loaded>
      </div>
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
        {m.presence?.emoji} <bdi>{m.presence?.text}</bdi> {m.presence?.quiet && t("Off until {time}", { time: moment(m.presence.back_at ?? 0, { weekday: "short", hour: "numeric", minute: "2-digit" }) })}
      </span>
    ));
}

/** A channel or direct conversation, and beside it a thread or what there is to know about it. */
function Channel() {
  const { id = "", message } = useParams();
  const narrow = useNarrow();
  const snug = useSnug();
  // Where a keyboard would cover half of the conversation, it waits until someone wants to write.
  const pointed = useMedia("(pointer: fine)");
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
              <SharedMark shared={c.shared} />
              <Presences id={id} />
              <AnsweredFor sponsors={c.sponsors} />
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
            autoFocus={!beside && !n && pointed}
            {...(c.channel.over ? { join: <Over channel={c.channel} /> } : {})}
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
              <Notice title={c.channel.kind === "direct" ? t("Nothing said yet") : t("The beginning of {channel}", { channel: `#${c.name}` })}>
                <p>{c.channel.kind === "direct" ? (c.sponsors.length > 0 ? t("What is written here is seen by those in it, and by whoever answers for the agents.") : t("What is written here is seen by the people in it and nobody else.")) : c.channel.purpose ? <bdi>{c.channel.purpose}</bdi> : t("Write the first message below.")}</p>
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
