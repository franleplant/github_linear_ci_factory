// Many channels: favorites and sections at the side, and changing several at once (CHAT-19).
import { ChevronDown, ChevronRight, Hash, Lock, Search, X } from "lucide-react";
import { type ReactNode, useState } from "react";
import { useSearchParams } from "react-router";
import { call, useAct, useRead } from "../../api/client";
import type { ChannelLine, ChannelFound, ChannelSection } from "../../api/ops.gen";
import { plural, rich, t } from "../../text";
import { Act, Asked, Dialog, Form, Loaded, Menu, Notice, Page, Row, Rows, Tabs, Tag, TextField, Time, toast } from "../../ui";
import { setPrefs, usePrefs } from "../../ui/prefs";
import { MoreButton, useMore } from "./Views";
import { excerpt } from "./parts";

function NameSection(p: { section?: ChannelSection; channels?: string[]; onClose: () => void }) {
  const { section, channels = [] } = p;
  return (
    <Dialog open label={section ? t("Rename section") : t("New section")} onClose={p.onClose}>
      <Form op="chat.save_section" submit={section ? t("Rename") : t("Make section")} editing={undefined} onCancel={p.onClose} onDone={p.onClose} input={(f) => ({ name: String(f.get("name")), channels, ...(section ? { section: section.id } : {}) })}>
        <TextField name="name" label={t("Name")} hint={t("Only you see your sections.")} required autoFocus maxLength={80} defaultValue={section?.name ?? ""} />
      </Form>
    </Dialog>
  );
}

/** Says why something from a menu did not happen, since the menu is gone by then. */
const problem = { onError: (e: { message: string }) => toast({ text: e.message, problem: true }) };

/** What to do with one conversation at the side. */
export function LineMenu(p: { line: ChannelLine; sections: ChannelSection[] }) {
  const { channel, favorite, section, muted, name } = p.line;
  const [asks, setAsks] = useState<"section" | "leave" | null>(null);
  const arrange = useAct("chat.arrange_channels");
  const mute = useAct("chat.mute_channels");
  const channels = [channel.id];
  const put = (to: string) => arrange.mutate({ channels, section: to }, problem);
  return (
    <>
      <Menu
        label={t("Arrange {name}", { name })}
        choices={[
          { name: favorite ? t("Remove from favorites") : t("Add to favorites"), run: () => arrange.mutate({ channels, favorite: !favorite }, problem) },
          ...p.sections.filter((s) => s.id !== section).map((s) => ({ name: t("Move to {section}", { section: s.name }), run: () => put(s.id) })),
          ...(section ? [{ name: t("Take out of its section"), run: () => put("") }] : []),
          { name: t("Move to a new section"), run: () => setAsks("section") },
          { name: muted ? t("Unmute") : t("Mute"), run: () => mute.mutate({ channels, muted: !muted }, problem) },
          ...(channel.kind === "direct" ? [] : [{ name: t("Leave"), run: () => setAsks("leave") }]),
        ]}
      />
      {asks === "section" && <NameSection channels={channels} onClose={() => setAsks(null)} />}
      {asks === "leave" && <Asked op="chat.leave_channel" input={{ channel: channel.id }} label={t("Leave {name}", { name })} onClose={() => setAsks(null)} />}
    </>
  );
}

/**
 * A part of the list at the side that can be closed. What is new in it still shows then, so that closing
 * one hides nothing that waits.
 */
export function Group(p: { id: string; name: string; lines: ChannelLine[]; section?: ChannelSection; sections: ChannelSection[]; line: (l: ChannelLine) => ReactNode }) {
  const { closed } = usePrefs();
  const [asks, setAsks] = useState<"rename" | "delete" | null>(null);
  const save = useAct("chat.save_section");
  const { section, sections } = p;
  const isClosed = closed.includes(p.id);
  const at = sections.findIndex((s) => s.id === section?.id);
  const move = (to: number) => section && save.mutate({ name: section.name, section: section.id, at: to }, problem);
  const shown = isClosed ? p.lines.filter((l) => l.unread > 0) : p.lines;
  return (
    <nav aria-label={section ? t("Section {name}", { name: section.name }) : p.name} className="chat-group">
      <header>
        <h2>
          <button type="button" aria-expanded={!isClosed} onClick={() => setPrefs({ closed: isClosed ? closed.filter((x) => x !== p.id) : [...closed, p.id] })}>
            {isClosed ? <ChevronRight className="flip" aria-hidden="true" /> : <ChevronDown aria-hidden="true" />}
            <bdi>{p.name}</bdi>
          </button>
        </h2>
        {section && (
          <Menu
            label={t("Change section {name}", { name: section.name })}
            choices={[
              { name: t("Rename"), run: () => setAsks("rename") },
              ...(at > 0 ? [{ name: t("Move up"), run: () => move(at - 1) }] : []),
              ...(at < sections.length - 1 ? [{ name: t("Move down"), run: () => move(at + 1) }] : []),
              { name: t("Delete"), run: () => setAsks("delete") },
            ]}
          />
        )}
      </header>
      {shown.map(p.line)}
      {p.lines.length === 0 && <p className="muted small">{t("Nothing in here yet. A channel's menu can move it here.")}</p>}
      {section && asks === "rename" && <NameSection section={section} onClose={() => setAsks(null)} />}
      {section && asks === "delete" && <Asked op="chat.delete_section" input={{ section: section.id }} label={t("Delete section {name}", { name: section.name })} onClose={() => setAsks(null)} />}
    </nav>
  );
}

/** Changes all chosen channels together. */
function Bar(p: { chosen: ChannelFound[]; sections: ChannelSection[]; onDone: () => void }) {
  const [naming, setNaming] = useState(false);
  const arrange = useAct("chat.arrange_channels");
  const mute = useAct("chat.mute_channels");
  const leave = useAct("chat.leave_channels");
  const n = p.chosen.length;
  const channels = p.chosen.map((c) => c.id);
  const then = (text: string) => ({
    onSuccess: () => {
      toast({ text });
      p.onDone();
    },
    ...problem,
  });
  const put = (section: string) => arrange.mutate({ channels, section }, then(plural(n, { one: "{n} channel moved", other: "{n} channels moved" })));
  const busy = arrange.isPending || mute.isPending || leave.isPending;
  return (
    <div role="region" className="bulk" aria-label={t("Chosen channels")} aria-busy={busy}>
      <strong role="status">{plural(n, { one: "{n} chosen", other: "{n} chosen" })}</strong>
      <button
        type="button"
        className="button"
        aria-disabled={busy}
        onClick={() =>
          !busy &&
          leave.mutate(
            { channels },
            {
              onSuccess: (all) => {
                const still = all.filter((x) => x.still_in);
                const left = all.length - still.length;
                if (left > 0) toast({ text: plural(left, { one: "You left {n} channel", other: "You left {n} channels" }) });
                for (const x of still.slice(0, 3)) toast({ text: `#${x.name}: ${x.still_in ?? ""}`, problem: true });
                p.onDone();
              },
              ...problem,
            },
          )
        }
      >
        {t("Leave")}
      </button>
      <Menu
        label={t("Mute or unmute")}
        button={t("Mute")}
        choices={[
          { name: t("Mute"), run: () => mute.mutate({ channels, muted: true }, then(plural(n, { one: "{n} channel muted", other: "{n} channels muted" }))) },
          { name: t("Unmute"), run: () => mute.mutate({ channels, muted: false }, then(plural(n, { one: "{n} channel unmuted", other: "{n} channels unmuted" }))) },
        ]}
      />
      <Menu
        label={t("Move to a section")}
        button={t("Section")}
        choices={[...p.sections.map((s) => ({ name: s.name, run: () => put(s.id) })), { name: t("New section"), run: () => setNaming(true) }, { name: t("None"), run: () => put("") }]}
      />
      <button type="button" className="button" aria-disabled={busy} onClick={() => !busy && arrange.mutate({ channels, favorite: true }, then(plural(n, { one: "{n} favorite added", other: "{n} favorites added" })))}>
        {t("Add to favorites")}
      </button>
      <button type="button" className="icon-button" aria-label={t("Choose none")} onClick={p.onDone}>
        <X aria-hidden="true" />
      </button>
      {naming && (
        <NameSection
          channels={channels}
          onClose={() => {
            setNaming(false);
            p.onDone();
          }}
        />
      )}
    </div>
  );
}

/** Every channel there is to join, those one is in, and those that are closed. */
export function Browse() {
  const [params, setParams] = useSearchParams();
  const view = params.get("view") ?? "";
  const text = params.get("q") ?? "";
  const mine = view === "mine";
  const input = { archived: view === "archived", ...(mine ? { joined: true } : {}), ...(text ? { text } : {}) };
  const { read, more } = useMore<ChannelFound>("chat.channels", input, (after) => call("chat.channels", { ...input, after }));
  const overview = useRead("chat.overview", {}).data;
  const [ids, setIds] = useState<Set<string>>(new Set());
  const toggle = (id: string) => setIds((now) => (now.has(id) ? new Set([...now].filter((x) => x !== id)) : new Set([...now, id])));
  const none = () => setIds(new Set());
  const lines = new Map((overview?.channels ?? []).map((l) => [l.channel.id, l]));
  const old = [...lines.values()].filter((l) => l.unread_since);
  const to = (v: string) => (v ? `/chat/browse?view=${v}` : "/chat/browse");
  return (
    <Page
      title={t("All channels")}
      tabs={
        <Tabs
          label={t("Which channels")}
          at={to(view)}
          tabs={[
            { to: to(""), name: t("Open") },
            { to: to("mine"), name: t("You are in"), count: lines.size },
            { to: to("archived"), name: t("Archived") },
          ]}
        />
      }
    >
      <div className="field chat-with-icon">
        <Search aria-hidden="true" />
        <input
          type="search"
          aria-label={t("Find a channel")}
          placeholder={t("Find a channel")}
          defaultValue={text}
          dir="auto"
          onChange={(e) => {
            const q = e.target.value;
            setParams(() => {
              // Not as last drawn: whoever typed right after changing the tab would be sent back to the one before.
              const p = new URLSearchParams(window.location.search);
              if (q) p.set("q", q);
              else p.delete("q");
              return p;
            }, { replace: true });
          }}
        />
      </div>
      {mine && old.length > 0 && (
        <Notice title={plural(old.length, { one: "You have not read {n} of these for over a month", other: "You have not read {n} of these for over a month" })}>
          <p>{old.map((l) => `#${l.name}`).slice(0, 8).join(", ")}{old.length > 8 && ` ${t("and more")}`}</p>
          <span className="actions">
            <button type="button" className="button" onClick={() => setIds(new Set(old.map((l) => l.channel.id)))}>
              {t("Choose them")}
            </button>
            <Act op="chat.keep_channels" input={{ channels: old.map((l) => l.channel.id) }} label={t("Stay in all of them")} />
          </span>
        </Notice>
      )}
      <Loaded
        read={read}
        empty={(r) =>
          r.items.length === 0 && (
            <Notice title={text ? t("No channel has that in its name or purpose") : view === "archived" ? t("No archived channels") : mine ? t("You are in no channel yet") : t("No channels yet")}>
              <p>{view === "archived" ? t("A channel that is no longer needed can be archived in its details. Everything in it can still be found.") : t("Create the first one with New channel, at the side.")}</p>
            </Notice>
          )
        }
      >
        {(r) => {
          const chosen = r.items.filter((c) => ids.has(c.id) && c.joined);
          return (
            <>
              <Rows label={t("Channels")}>
                {r.items.map((c) => (
                  <Row
                    key={c.id}
                    lead={
                      <>
                        {mine && (
                          <label className="choose">
                            <input type="checkbox" checked={ids.has(c.id)} onChange={() => toggle(c.id)} aria-label={t("Choose {title}", { title: c.name })} />
                          </label>
                        )}
                        {c.kind === "private" ? <Lock className="muted" aria-label={t("Private")} /> : <Hash className="muted" aria-hidden="true" />}
                      </>
                    }
                    title={c.name}
                    to={`/chat/c/${c.id}`}
                    meta={
                      <span className="channel-about">
                        <bdi>{excerpt(c.purpose, 60)}</bdi>
                        <span>{plural(c.members, { one: "{n} member", other: "{n} members" })}</span>
                        {c.last_at > 0 && <span>{rich("last message {time}", { time: <Time key="t" at={c.last_at} /> })}</span>}
                      </span>
                    }
                    status={mine && lines.get(c.id)?.muted ? <Tag>{t("Muted")}</Tag> : !mine && c.joined && <Tag>{t("Joined")}</Tag>}
                    actions={!c.archived && !c.joined && <Act op="chat.join_channel" input={{ channel: c.id }} />}
                  />
                ))}
              </Rows>
              <MoreButton next={r.next} onMore={more} />
              {mine && chosen.length > 0 && <Bar chosen={chosen} sections={overview?.sections ?? []} onDone={none} />}
            </>
          );
        }}
      </Loaded>
    </Page>
  );
}
