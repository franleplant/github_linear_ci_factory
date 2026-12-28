import { CheckCheck, MessageSquare, Search } from "lucide-react";
import { type ReactNode, useMemo, useState } from "react";
import { Link, useNavigate, useParams, useSearchParams } from "react-router";
import { call, useAll, useGathered, useRead } from "../../api/client";
import type { About, Card, DecisionOut, MessageFound, Has, MessageShown, Unread as Pile, Worth, Writer } from "../../api/ops.gen";
import { fullTime, list, plural, rich, t } from "../../text";
import { EVERYONE, Act, Loaded, Notice, Page, Section, Tabs, Tag, Time, useGlance, useNames, usePrefs, Reference, Waiting } from "../../ui";
import { DecisionRow, Repeats } from "./Decision";
import { StandingAnswers } from "./Standing";
import { Cards, Excerpt, threadPath, useDo } from "./Message";
import { sameVoice } from "./parts";
import { visits } from "./talk";

/** The same question from several agents, which Now shows as one. `messages` are in the order of the page. */
function useRepeats(messages: MessageShown[]) {
  const asked = messages.flatMap((m) => (m.decision ? [m.decision] : []));
  const now = useRead("home.show", {}, asked.length > 1).data;
  return useMemo(
    () =>
      new Map(
        (now?.needs ?? []).flatMap((need) => {
          const same = new Set((need.same ?? []).map((s) => s.about));
          const here = asked.filter((d) => same.has(`decision:${d}`));
          const [first] = here;
          return first ? here.map((d) => [d, { first, need }] as const) : [];
        }),
      ),
    [now, asked.join()],
  );
}

/**
 * Gives messages away from their conversation the previews of what they link to, and shows a question
 * that several asked once.
 */
function WithCards(p: { messages: MessageShown[]; children: ReactNode }) {
  const repeats = useRepeats(p.messages);
  const objects = [...new Set(p.messages.flatMap((m) => (m.shows ? [m.shows] : (m.objects ?? []))))].slice(0, 100);
  const read = useRead("chat.previews", { objects }, objects.length > 0);
  const cards = useMemo(() => new Map<string, Card | null>(objects.flatMap((o, i) => (read.data ? [[o, read.data.cards[i] ?? null] as const] : []))), [read.data, objects.join()]);
  return (
    <Cards.Provider value={cards}>
      <Repeats.Provider value={repeats}>{p.children}</Repeats.Provider>
    </Cards.Provider>
  );
}

export const conversationPath = (a: Pick<About, "id"> & { channel?: About["channel"] }): string => {
  const [kind, id = ""] = a.id.split(":");
  if (kind === "channel") return `/chat/c/${id}`;
  if (kind === "thread") return a.channel ? `/chat/c/${a.channel.id}/t/${id}` : `/chat/t/${id}`;
  return `/at/${a.id}`;
};
/** What a conversation is called. One about an object, such as a ticket, is called what that object is. */
function PlaceName(p: { about: About }) {
  const { id, channel, name } = p.about;
  const chat = id.startsWith("channel:") || id.startsWith("thread:");
  const object = useGlance(chat ? "" : id).data;
  return chat && channel && id.startsWith("channel:") && channel.kind !== "direct" ? `#${name}` : (object?.title ?? name);
}

/** All pages of a list, one after another, as they are asked for. */
export function useMore<T>(op: "chat.mentions" | "chat.search" | "decisions.list" | "chat.channels", input: object, items: (after: string | null) => Promise<{ items: T[]; next?: string | null }>, enabled = true) {
  const [pages, setPages] = useState(1);
  const read = useGathered(
    op,
    { ...input, pages } as never,
    async () => {
      const all: T[] = [];
      let after: string | null = null;
      for (let n = 0; n < pages; n++) {
        const page: { items: T[]; next?: string | null } = await items(after);
        all.push(...page.items);
        after = page.next ?? null;
        if (!after) break;
      }
      return { items: all, next: after };
    },
    enabled,
  );
  return { read, more: () => setPages(pages + 1) };
}
export const MoreButton = (p: { next: string | null; onMore: () => void }) =>
  p.next ? (
    <button type="button" className="button quiet" onClick={p.onMore}>
      {t("Show more")}
    </button>
  ) : null;

/** Where someone answers a message: under it in a channel, and else in its own conversation. */
const answerAt = (a: About, m: MessageShown): string => (a.id.startsWith("channel:") && a.channel?.kind !== "direct" ? threadPath(m) : conversationPath(a));
const Excerpts = (p: { about: About; of: MessageShown[]; mine?: ReadonlySet<string> }) => (
  <ul className="excerpts" data-close="true">
    {p.of.map((m, i) => (
      <Excerpt
        key={m.id}
        m={m}
        on={!p.mine?.has(m.id) && sameVoice(p.of[i - 1], m)}
        note={p.mine?.has(m.id) && <Tag tone="active">{t("For you")}</Tag>}
        actions={
          <Link className="icon-button" to={answerAt(p.about, m)} aria-label={t("Reply")} title={t("Reply")}>
            <MessageSquare aria-hidden="true" />
          </Link>
        }
      />
    ))}
  </ul>
);
/** Where a message is, for a list of messages from many places. What is in nobody else's company says no place. */
function usePlaces() {
  const all = useRead("chat.overview", {}).data;
  return ({ message: m, place_name }: MessageFound): { place?: string } => {
    if (place_name === m.author.name) return {};
    const channel = all?.channels.some((c) => c.channel.id === m.channel);
    const place = channel ? `#${place_name}` : place_name;
    return { place: channel && m.conversation.startsWith("thread:") ? t("a thread in {place}", { place }) : place };
  };
}
const fromAgents = (n: number) => plural(n, { one: "{n} message from an agent", other: "{n} messages from agents" });

/**
 * What people wrote, and what is for the reader, comes first. What agents wrote for nobody in particular
 * is one line for each conversation, and opens (CHAT-10). The server says which that is.
 */
function Piles(p: { piles: Pile[] }) {
  const { full } = usePrefs();
  const mine = new Set(p.piles.flatMap((x) => x.for_you ?? []));
  const sorted = p.piles.map((x) => {
    const aside = new Set(x.aside);
    return { x, first: x.messages.filter((m) => !aside.has(m.id)), others: x.messages.filter((m) => aside.has(m.id)), agents: x.from_agents ?? 0 };
  });
  // What was written to the reader comes first, then where they are named and threads they are in, then the rest.
  const rank = (s: (typeof sorted)[number]) => (s.x.about.channel?.kind === "direct" ? 0 : s.x.about.id.startsWith("thread:") || s.first.some((m) => mine.has(m.id)) ? 1 : 2);
  const people = sorted.filter((s) => s.first.length > 0).sort((a, b) => rank(a) - rank(b));
  const between = sorted.filter((s) => s.first.length === 0);
  const read = (x: Pile) => <Act op="chat.mark_read" input={{ conversation: x.about.id, upto: x.about.last }} />;
  const left = (x: Pile, n: number) =>
    n > 0 && (
      <Link className="small" to={conversationPath(x.about)}>
        {plural(n, { one: "{n} more in the conversation", other: "{n} more in the conversation" })}
      </Link>
    );
  const name = (x: Pile) => (
    <Link to={conversationPath(x.about)} dir="auto">
      <PlaceName about={x.about} />
    </Link>
  );
  return (
    <WithCards messages={[...people, ...between].flatMap(({ first, others }) => [...first, ...others])}>
      {people.map(({ x, first, others, agents }) => (
          <section key={x.about.id} className="pile">
            <header>
              <h2>
                {name(x)} <span className="count">{plural(x.count, { one: "{n} new", other: "{n} new" })}</span>
              </h2>
              {read(x)}
            </header>
            <Excerpts about={x.about} of={first} {...(x.about.channel?.kind === "direct" ? {} : { mine })} />
            {agents > 0 && (
              <details open={full}>
                <summary>{fromAgents(agents)}</summary>
                <Excerpts about={x.about} of={others} />
                {left(x, agents - others.length)}
              </details>
            )}
            {left(x, x.count - first.length - agents)}
          </section>
        ))}
      {between.length > 0 && (
        <Section title={t("Only agents wrote here")}>
          <ul className="between">
            {between.map(({ x, others, agents }) => (
              <li key={x.about.id} className="pile">
                <header>
                  <h3>{name(x)}</h3>
                  {read(x)}
                </header>
                <details open={full}>
                  <summary>{fromAgents(x.count)}</summary>
                  <Excerpts about={x.about} of={others} />
                  {left(x, agents - others.length)}
                </details>
              </li>
            ))}
          </ul>
        </Section>
      )}
    </WithCards>
  );
}

/** Everything not read, in one place (CHAT-10). */
export function Unread() {
  const read = useRead("chat.unread", {});
  const overview = useRead("chat.overview", {});
  const act = useDo();
  const none = overview.data && overview.data.channels.length + overview.data.direct.length === 0;
  return (
    <Page
      title={t("Unread")}
      actions={
        (read.data?.conversations.length ?? 0) > 1 && (
          <button type="button" className="button" onClick={() => read.data?.conversations.forEach((c) => act("chat.mark_read", { conversation: c.about.id, upto: c.about.last }))}>
            <CheckCheck aria-hidden="true" />
            {t("Mark all as read")}
          </button>
        )
      }
    >
      <Loaded
        read={read}
        empty={(r) =>
          r.conversations.length === 0 &&
          (none ? (
            <Notice title={t("You are in no channel yet")}>
              <p>{t("Join the channels whose work you follow. What is new in them comes here.")}</p>
              <Link className="button" to="/chat/browse">
                {t("Find a channel")}
              </Link>
            </Notice>
          ) : (
            <Notice title={t("You have read everything")}>
              <p>{t("New messages in your channels, direct messages and threads you follow come here.")}</p>
            </Notice>
          ))
        }
      >
        {(r) => <Piles piles={r.conversations} />}
      </Loaded>
    </Page>
  );
}

export function Threads() {
  const read = useRead("chat.unread", { threads_only: true });
  return (
    <Page title={t("Threads")}>
      <Loaded
        read={read}
        empty={(r) =>
          r.conversations.length === 0 && (
            <Notice title={t("No new replies")}>
              <p>{t("Threads you wrote in or follow come here when someone replies.")}</p>
            </Notice>
          )
        }
      >
        {(r) => <Piles piles={r.conversations} />}
      </Loaded>
    </Page>
  );
}

const why = {
  mention: t("Mentions you"),
  group: t("Mentions your group"),
  everyone: t("To everyone"),
  direct: t("To you"),
  decision: t("Asks you to decide"),
  answer: t("Answers you"),
  not_sent: t("Could not be sent"),
};
export function Mentions() {
  const placed = usePlaces();
  const { read, more } = useMore("chat.mentions", {}, (after) => call("chat.mentions", { after }));
  return (
    <Page title={t("Mentions")}>
      <Loaded
        read={read}
        empty={(r) =>
          r.items.length === 0 && (
            <Notice title={t("Nobody mentioned you yet")}>
              <p>{t("Messages with your name, to a group you are in, or sent to you directly come here.")}</p>
            </Notice>
          )
        }
      >
        {(r) => (
          <WithCards messages={r.items.map((x) => x.found.message)}>
            <h2 className="unseen">{t("Messages")}</h2>
            <ul className="excerpts">
              {r.items.map(({ alert, found }) => (
                <Excerpt key={found.message.id} m={found.message} {...placed(found)} note={<Tag {...(alert.why === "mention" || alert.why === "decision" ? { tone: "active" as const } : {})}>{why[alert.why]}</Tag>} />
              ))}
            </ul>
            <MoreButton next={r.next} onMore={more} />
          </WithCards>
        )}
      </Loaded>
    </Page>
  );
}

const has: [Has, string][] = [
  ["file", t("a file")],
  ["link", t("a link to something here")],
  ["decision", t("a decision")],
  ["reaction", t("a reaction")],
];
/** Every filter is in the address, so a search can be kept and shared. */
export function SearchMessages() {
  const [params, setParams] = useSearchParams();
  const get = (k: string) => params.get(k) ?? "";
  const set = (k: string, v: string) => {
    // From the address itself. What is drawn can be older, and a choice made right after typing would undo the typing.
    const p = new URLSearchParams(location.search);
    if (v) p.set(k, v);
    else p.delete(k);
    setParams(p, { replace: true });
  };
  const members = useAll("access.members", EVERYONE);
  const channels = useRead("chat.overview", {});
  const placed = usePlaces();
  const day = (k: string, end: boolean) => (get(k) ? new Date(`${get(k)}T${end ? "23:59:59.999" : "00:00:00"}`).getTime() : null);
  const input = { text: get("q"), by: get("by") || null, channel: get("in") || null, has: (get("has") || null) as Has | null, from: day("from", false), to: day("to", true) };
  const asked = ["q", "by", "in", "has", "from", "to"].some((k) => get(k) !== "");
  const { read, more } = useMore<MessageFound>("chat.search", input, (after) => call("chat.search", { ...input, after }), asked);
  const places = [...(channels.data?.channels ?? []).map((c) => ({ id: c.channel.id, name: `#${c.name}` })), ...(channels.data?.direct ?? []).map((c) => ({ id: c.channel.id, name: c.name }))];
  return (
    <Page title={t("Search messages")}>
      <search className="chat-search">
        <div className="field chat-with-icon">
          <Search aria-hidden="true" />
          <input type="search" autoFocus aria-label={t("Words")} placeholder={t("Words, in any order")} defaultValue={get("q")} dir="auto" onChange={(e) => set("q", e.target.value)} />
        </div>
        <label>
          {t("From")}
          <select aria-label={t("From")} value={get("by")} onChange={(e) => set("by", e.target.value)}>
            <option value="">{t("Anyone")}</option>
            {members.data?.items.map((m) => (
              <option key={m.id} value={m.id} dir="auto">
                {m.name}
              </option>
            ))}
          </select>
        </label>
        <label>
          {t("In")}
          <select aria-label={t("In")} value={get("in")} onChange={(e) => set("in", e.target.value)}>
            <option value="">{t("Anywhere")}</option>
            {places.map((c) => (
              <option key={c.id} value={c.id} dir="auto">
                {c.name}
              </option>
            ))}
          </select>
        </label>
        <label>
          {t("With")}
          <select aria-label={t("With")} value={get("has")} onChange={(e) => set("has", e.target.value)}>
            <option value="">{t("Anything")}</option>
            {has.map(([k, name]) => (
              <option key={k} value={k}>
                {name}
              </option>
            ))}
          </select>
        </label>
        <label>
          {t("After")}
          <input type="date" value={get("from")} onChange={(e) => set("from", e.target.value)} />
        </label>
        <label>
          {t("Before")}
          <input type="date" value={get("to")} onChange={(e) => set("to", e.target.value)} />
        </label>
      </search>
      {asked ? (
        <Loaded
          read={read}
          empty={(r) =>
            r.items.length === 0 &&
            !r.next && (
              <Notice title={t("No message fits")}>
                <p>{t("Only messages you can read are searched, and each has to have all of the words. Try fewer.")}</p>
              </Notice>
            )
          }
        >
          {(r) => (
            <WithCards messages={r.items.map((x) => x.message)}>
              <h2 className="unseen">{t("Messages")}</h2>
              <ul className="excerpts">
                {r.items.map((f) => (
                  <Excerpt key={f.message.id} m={f.message} {...placed(f)} />
                ))}
              </ul>
              <MoreButton next={r.next} onMore={more} />
            </WithCards>
          )}
        </Loaded>
      ) : (
        <Notice title={t("Find what was said")}>
          <p>{t("Type a word, or choose who wrote it, where, or what it has.")}</p>
        </Notice>
      )}
    </Page>
  );
}

/** The questions, and in a list of its own what people have settled in advance. */
export function Decisions() {
  const [params, setParams] = useSearchParams();
  const view = params.get("view") ?? "";
  const text = params.get("q") ?? "";
  const standing = view === "standing";
  // Only what one standing answer settled, for whoever comes from there.
  const settledBy = params.get("standing");
  // Only what one agent or workflow asked, for whoever comes from its page.
  const askedBy = params.get("by");
  const input = { ...(askedBy ? { by: askedBy } : {}), closed: view === "closed", mine: view === "", ...(text ? { text } : {}), ...(settledBy ? { standing: settledBy } : {}) };
  const { read, more } = useMore("decisions.list", input, (after) => call("decisions.list", { ...input, after }));
  // The same question from several is there once, as on Now, where one answer settles it for all of them.
  const now = useRead("home.show", {}, view === "");
  const groups = now.data?.needs.filter((n) => n.same) ?? [];
  const groupOf = (d: DecisionOut) => (view === "" ? groups.find((g) => g.same?.some((s) => s.about === `decision:${d.decision.id}`)) : undefined);
  const first = (d: DecisionOut, i: number, all: DecisionOut[]) => {
    const group = groupOf(d);
    return !group || all.findIndex((o) => groupOf(o) === group) === i;
  };
  return (
    <Page
      title={t("Decisions")}
      tabs={
        <Tabs
          label={t("Which decisions")}
          at={view ? `/chat/decisions?view=${view}` : "/chat/decisions"}
          tabs={[
            { to: "/chat/decisions", name: t("Waiting on you") },
            { to: "/chat/decisions?view=open", name: t("Open") },
            { to: "/chat/decisions?view=closed", name: t("Closed") },
            { to: "/chat/decisions?view=standing", name: t("Standing answers") },
          ]}
        />
      }
    >
      {view !== "" && !standing && (
        <div className="field chat-with-icon">
          <Search aria-hidden="true" />
          <input
            type="search"
            aria-label={t("Find a decision")}
            placeholder={t("Find a decision")}
            defaultValue={text}
            dir="auto"
            onChange={(e) => {
              const q = e.target.value;
              setParams((p) => {
                if (q) p.set("q", q);
                else p.delete("q");
                return p;
              }, { replace: true });
            }}
          />
        </div>
      )}
      {settledBy && (
        <p className="muted">
          {t("Only what one standing answer settled.")} <Link to="/chat/decisions?view=closed">{t("Show all")}</Link>
        </p>
      )}
      {askedBy && (
        <p className="muted">
          {rich("Only what {who} asked, open or not.", { who: <Reference key="w" subject={askedBy} /> })} <Link to="/chat/decisions?view=closed">{t("Show all")}</Link>
        </p>
      )}
      {standing ? (
        <StandingAnswers />
      ) : (
        <Loaded
          read={read}
          empty={(r) =>
            r.items.length === 0 && (
              <Notice title={view === "" ? t("Nothing waits on you") : t("No decisions here")}>
                <p>{t("Ask for one from any conversation. The question, the answer and who gave it stay here.")}</p>
              </Notice>
            )
          }
        >
          {(r) => now.isLoading && !now.isFetched ? <Waiting /> : (
            <>
              <h2 className="unseen">{t("Decisions")}</h2>
              <ul className="excerpts">
                {r.items.filter(first).map((d) => (
                  <DecisionRow key={d.decision.id} out={d} alike={groupOf(d)} />
                ))}
              </ul>
              <MoreButton next={r.next} onMore={more} />
            </>
          )}
        </Loaded>
      )}
    </Page>
  );
}

export function DecisionPage() {
  const { id = "" } = useParams();
  const read = useRead("decisions.get", { decision: id });
  return (
    <Page title={read.data?.decision.question ?? t("Decision")} crumbs={[{ name: t("Decisions"), to: "/chat/decisions" }]}>
      <Loaded read={read}>
        {(out) => (
          <ul className="excerpts">
            <DecisionRow out={out} alone />
            <li>
              <Link to={`/chat/m/${out.decision.message}`}>{t("Where it was asked")}</Link>
            </li>
          </ul>
        )}
      </Loaded>
    </Page>
  );
}

export function Scheduled() {
  const read = useRead("chat.scheduled", {});
  return (
    <Page title={t("Scheduled")}>
      <Loaded
        read={read}
        empty={(r) =>
          r.messages.length === 0 && (
            <Notice title={t("Nothing waits to be sent")}>
              <p>{t("Beside Send there is a clock, for messages that should arrive later.")}</p>
            </Notice>
          )
        }
      >
        {(r) => (
          <ul className="excerpts">
            {r.messages.map((m) => (
              <li key={m.id} className="later">
                <p className="byline small">
                  <strong>{m.refused ? t("Was not sent") : <time dateTime={new Date(m.at).toISOString()}>{fullTime(m.at)}</time>}</strong>
                  <Reference subject={m.conversation.replace(/^thread:/, "message:")} />
                </p>
                {m.refused && <p className="refusal">{m.refused}</p>}
                <p dir="auto">{m.text}</p>
                <Act op="chat.unschedule" input={{ id: m.id }} done={t("It will not be sent. Its text is in your drafts.")} />
              </li>
            ))}
          </ul>
        )}
      </Loaded>
    </Page>
  );
}

export function Pinned(p: { conversation: string }) {
  const read = useRead("chat.pinned", { conversation: p.conversation });
  return (
    <Loaded
      read={read}
      empty={(r) =>
        r.messages.length === 0 && (
          <Notice title={t("Nothing is pinned")}>
            <p>{t("Pin a message from its menu to keep it at hand for everyone here.")}</p>
          </Notice>
        )
      }
    >
      {(r) => (
        <WithCards messages={r.messages}>
          <ul className="excerpts">
            {r.messages.map((m) => (
              <Excerpt key={m.id} m={m} actions={<Act op="chat.pin" input={{ message: m.id, pinned: false }} label={t("Unpin")} />} />
            ))}
          </ul>
        </WithCards>
      )}
    </Loaded>
  );
}

const worth: Record<Worth, string> = {
  mentions_you: t("Mentions you"),
  open_decision: t("Waits for a decision"),
  decided: t("Decided"),
  became_work: t("Became work"),
  urgent: t("Urgent"),
  pinned: t("Pinned"),
  discussed: t("Much discussed"),
  question: t("A question"),
  from_person: t("From a person"),
};
const SINCE: [string, number][] = [
  [t("Your last visit"), 0],
  [t("A day"), 1],
  [t("A week"), 7],
  [t("A month"), 30],
];
const people = (by: Writer[]) => by.filter((w) => w.kind !== "agent").map((w) => w.name);
/** What happened since someone was last here. Only links to what people really wrote (CHAT-10). */
export function CatchUp(p: { conversation: string }) {
  const [days, setDays] = useState(0);
  // Looking at the conversation makes it read, so "your last visit" is what was new when it was
  // opened. The moment is fixed when it is chosen, so that the same question is not asked anew.
  const since = useMemo(() => (days ? { from: Date.now() - days * 86_400_000 } : { since: visits.get(p.conversation) ?? null }), [days, p.conversation]);
  const go = useNavigate();
  const name = useNames();
  const read = useRead("chat.catch_up", { conversation: p.conversation, ...since });
  return (
    <div className="catch-up">
      <label className="small">
        {t("Since")}{" "}
        <select value={days} onChange={(e) => setDays(Number(e.target.value))}>
          {SINCE.map(([label, d]) => (
            <option key={d} value={d}>
              {label}
            </option>
          ))}
        </select>
      </label>
      <Loaded
        read={read}
        empty={(c) =>
          c.messages === 0 && (
            <Notice title={t("Nothing new")}>
              <p>{t("You have seen everything here. To look back further, choose a longer time above.")}</p>
            </Notice>
          )
        }
      >
        {(c) => (
          <>
            {/* Who of the people wrote is worth a name. Ten agents by name would hide them. */}
            <p>
              {c.from_people > 0 && (
                <>
                  {plural(c.from_people, { one: "{n} message", other: "{n} messages" })}
                  {people(c.by).length > 0 && <> {rich("from {names}", { names: <bdi key="n">{list(people(c.by))}</bdi> })}</>}
                </>
              )}
              {c.messages > c.from_people && (
                <span className="muted">
                  {c.from_people > 0 && ", "}
                  {plural(c.messages - c.from_people, { one: "{n} from an agent or workflow", other: "{n} from agents and workflows" })}
                </span>
              )}
            </p>
            {c.objects.length > 0 && (
              <div className="about-what">
                <span className="muted small">{t("Talked about")}</span>
                {c.objects.map((o) => (
                  <Reference key={o} subject={o} />
                ))}
              </div>
            )}
            <ol className="highlights">
              {c.highlights.map((h) => (
                <li key={h.message.id}>
                  <button type="button" onClick={() => void go(`/chat/m/${h.message.id}`)}>
                    <span className="byline small">
                      <Tag {...(h.why === "mentions_you" || h.why === "open_decision" ? { tone: "active" as const } : {})}>{worth[h.why]}</Tag>
                      <bdi>{h.message.author.name || name(h.message.by)}</bdi>
                      {h.message.author.kind === "agent" && <Tag>{t("Agent")}</Tag>}
                      <Time at={h.message.at} />
                    </span>
                    <span dir="auto">{h.excerpt.replace(/@member:([\w-]+)/g, (_, m: string) => name(m))}</span>
                  </button>
                </li>
              ))}
            </ol>
            {c.not_looked_at > 0 && <p className="muted small">{plural(c.not_looked_at, { one: "{n} earlier message was not looked at for this.", other: "{n} earlier messages were not looked at for this." })}</p>}
            <p className="muted small">{t("Every line is something a person or agent wrote. Nothing here is written by a model.")}</p>
          </>
        )}
      </Loaded>
    </div>
  );
}
