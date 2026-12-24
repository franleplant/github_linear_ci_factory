import { AtSign, CalendarClock, CircleHelp, Paperclip, SendHorizontal, Siren, Smile, X } from "lucide-react";
import { type KeyboardEvent, type ReactNode, useEffect, useId, useMemo, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { type Refused, upload, useAll, useRead, useStart } from "../../api/client";
import type { File as Kept } from "../../api/ops.gen";
import { fullTime, plural, t } from "../../text";
import { EVERYONE, Avatar, Dialog, Emoji, Menu, NAMED_IN_TEXT, RefusalText, asWritten, mention, toast, useEmoji, useKinds } from "../../ui";
import { AskDecision } from "./Decision";
import { EmojiPicker } from "./Message";
import { EMOJI } from "./emoji";
import { type Writing, useDraft } from "./talk";

type Offer = { key: string; insert: string; name: string; note?: string; icon: ReactNode };

/** What can follow an @, a # or a colon, by what was typed so far. */
function useOffers(find: { sign: string; text: string } | null): Offer[] {
  const members = useAll("access.members", EVERYONE);
  const groups = useAll("chat.groups", {});
  const teams = useAll("access.teams", {});
  const own = [...useEmoji().keys()];
  const kinds = useKinds();
  // Tickets and other things by their words. A number alone is more often a number than a name.
  const words = find?.sign === "#" && find.text.length > 1 && /\p{L}/u.test(find.text) ? find.text : "";
  const things = useRead("search.find", { text: words, kinds: NAMED_IN_TEXT, limit: 8 }, words !== "");
  return useMemo(() => {
    if (!find) return [];
    const text = find.text.toLowerCase();
    if (find.sign === "#")
      return (words && things.data ? things.data.items : []).map((f) => {
        const kind = kinds.find((k) => f.subject.startsWith(`${k.kind}:`));
        return { key: f.subject, insert: asWritten(f.subject), name: f.title, note: kind?.name ?? "", icon: kind && <kind.icon aria-hidden="true" /> };
      });
    if (find.sign === ":") {
      if (text.length < 2) return [];
      const all: Offer[] = [
        ...own.map((n) => ({ key: n, insert: `:${n}:`, name: n, icon: <Emoji of={`:${n}:`} /> })),
        ...EMOJI.map(([e, n]) => ({ key: e, insert: e, name: n, icon: <Emoji of={e} /> })),
      ];
      return all.filter((o) => o.name.toLowerCase().includes(text)).slice(0, 8);
    }
    const people = members.data?.items.filter((m) => m.active) ?? [];
    const at = <AtSign aria-hidden="true" />;
    const all: Offer[] = [
      ...people.map((m) => ({
        key: m.id,
        insert: mention(m, people),
        name: m.name,
        note: m.kind === "agent" ? t("Agent") : "",
        icon: <Avatar member={m} />,
      })),
      ...(groups.data?.items ?? []).map((g) => ({ key: g.handle, insert: `@${g.handle}`, name: g.name, note: plural(g.members.length, { one: "{n} member", other: "{n} members" }), icon: at })),
      ...(teams.data?.items ?? []).map((x) => ({ key: x.scope, insert: `@${x.scope.slice("team:".length)}`, name: x.name, note: t("Team"), icon: at })),
      { key: "channel", insert: "@channel", name: t("channel"), note: t("Everyone here"), icon: at },
    ];
    const starts = (o: Offer) => [o.name, o.insert.slice(1)].some((x) => x.toLowerCase().startsWith(text));
    const has = (o: Offer) => o.name.toLowerCase().includes(text);
    return [...all.filter(starts), ...all.filter((o) => !starts(o) && has(o))].slice(0, 8);
  }, [find?.sign, find?.text, members.data, groups.data, teams.data, things.data, own.join()]);
}

const HOUR = 3_600_000;
function nextAt(day: number | null, hour: number): number {
  const d = new Date();
  d.setHours(hour, 0, 0, 0);
  do d.setDate(d.getDate() + 1);
  while (day !== null && d.getDay() !== day);
  return d.getTime();
}

/**
 * Where a message is written. Enter sends it, and Shift with Enter starts a new line. On a phone
 * Enter is a new line, because there the button is close.
 */
export function Composer(p: { conversation: string; label: string; inThread?: boolean; decisions?: boolean; onSend: (m: Writing) => void; onEditLast?: () => void; autoFocus?: boolean; children?: ReactNode }) {
  const id = useId();
  const box = useRef<HTMLTextAreaElement>(null);
  const picker = useRef<HTMLInputElement>(null);
  const start = useStart();
  const draft = useDraft(p.conversation);
  const [text, setText] = useState<string | null>(null);
  const [files, setFiles] = useState<{ key: string; name: string; file?: Kept }[]>([]);
  const [urgent, setUrgent] = useState(false);
  const [also, setAlso] = useState(false);
  const [asking, setAsking] = useState<"decision" | "time" | null>(null);
  const [error, setError] = useState<Refused | null>(null);
  const [find, setFind] = useState<{ sign: string; text: string; from: number } | null>(null);
  const [at, setAt] = useState(0);
  const offers = useOffers(find);
  const value = text ?? draft.saved;
  const ready = files.every((f) => f.file) && (value.trim() !== "" || files.length > 0);

  // What was typed on another device appears here, unless something is being typed here.
  useEffect(() => {
    if (text !== null && text === draft.saved && document.activeElement !== box.current) setText(null);
  }, [text, draft.saved]);

  const write = (next: string) => {
    setText(next);
    draft.save(next);
  };
  const look = (e: HTMLTextAreaElement) => {
    const before = e.value.slice(0, e.selectionStart);
    const m = /(?:^|[\s(])([@:#])([\p{L}\p{N}_-]*)$/u.exec(before);
    setFind(m ? { sign: m[1] ?? "", text: m[2] ?? "", from: before.length - (m[2]?.length ?? 0) - 1 } : null);
    setAt(0);
  };
  const insert = (what: string, from?: number) => {
    const e = box.current;
    const end = e?.selectionStart ?? value.length;
    const begin = from ?? end;
    const before = value.slice(0, begin);
    const space = from === undefined && before && !/\s$/.test(before) ? " " : "";
    const to = begin + space.length + what.length + 1;
    const place = () => {
      box.current?.focus();
      box.current?.setSelectionRange(to, to);
    };
    const put = () => {
      write(`${before}${space}${what} ${value.slice(end)}`);
      setFind(null);
    };
    if (from === undefined) {
      put();
      // Once the list it was picked from has closed.
      requestAnimationFrame(place);
    } else {
      // At once, so that what someone types right after a name comes after it.
      flushSync(put);
      place();
    }
  };
  const add = async (list: Iterable<File>) => {
    setError(null);
    for (const f of list) {
      const key = crypto.randomUUID();
      setFiles((all) => [...all, { key, name: f.name }]);
      try {
        const file = await upload(f);
        setFiles((all) => all.map((x) => (x.key === key ? { ...x, file } : x)));
      } catch (e) {
        setFiles((all) => all.filter((x) => x.key !== key));
        setError(e as Refused);
      }
    }
  };
  const clear = () => {
    setText("");
    draft.save("");
    setFiles([]);
    setUrgent(false);
    setAlso(false);
    setError(null);
    setFind(null);
  };
  const ids = () => files.flatMap((f) => (f.file ? [f.file.id] : []));
  const send = () => {
    if (!ready) return;
    p.onSend({ text: value.trim(), files: ids(), ...(urgent ? { urgent } : {}), ...(also ? { in_channel_too: true } : {}) });
    clear();
    box.current?.focus();
  };
  const later = (when: number) => {
    setAsking(null);
    start("chat.schedule", { conversation: p.conversation, text: value.trim(), files: ids(), at: when }).then(
      () => {
        clear();
        toast({ text: t("Will be sent {time}", { time: fullTime(when) }) });
      },
      (e: Refused) => setError(e),
    );
  };
  const choose = (o: Offer | undefined) => o && find && insert(o.insert, find.from);
  const keys = (e: KeyboardEvent) => {
    if (e.nativeEvent.isComposing) return;
    if (offers.length) {
      if (e.key === "ArrowDown") setAt((at + 1) % offers.length);
      else if (e.key === "ArrowUp") setAt((at - 1 + offers.length) % offers.length);
      else if (e.key === "Enter" || e.key === "Tab") choose(offers[at]);
      else if (e.key === "Escape") setFind(null);
      else return;
      e.preventDefault();
      return;
    }
    if (e.key === "Enter" && !e.shiftKey && !matchMedia("(pointer: coarse)").matches) {
      e.preventDefault();
      send();
    } else if (e.key === "ArrowUp" && value === "" && p.onEditLast) {
      e.preventDefault();
      p.onEditLast();
    }
  };
  const choices = [
    { name: t("In 1 hour"), run: () => later(Date.now() + HOUR) },
    { name: t("Tomorrow at 9"), run: () => later(nextAt(null, 9)) },
    { name: t("Monday at 9"), run: () => later(nextAt(1, 9)) },
    { name: t("Choose a time"), run: () => setAsking("time") },
  ];
  return (
    <div
      className="composer"
      onDragOver={(e) => e.dataTransfer.types.includes("Files") && e.preventDefault()}
      onDrop={(e) => {
        if (!e.dataTransfer.files.length) return;
        e.preventDefault();
        void add(e.dataTransfer.files);
      }}
    >
      {p.children}
      {offers.length > 0 && (
        <div role="listbox" id={`${id}-offers`} aria-label={t("Suggestions")} className="popover offers">
          {offers.map((o, i) => (
            <div
              key={o.key}
              id={`${id}-${i}`}
              role="option"
              aria-selected={i === at}
              className="option"
              onPointerMove={() => setAt(i)}
              onPointerDown={(e) => {
                e.preventDefault();
                choose(o);
              }}
            >
              {o.icon}
              <span dir="auto">{o.name}</span>
              {o.note && <span className="muted small">{o.note}</span>}
            </div>
          ))}
        </div>
      )}
      <textarea
        ref={box}
        rows={1}
        dir="auto"
        autoFocus={p.autoFocus}
        aria-label={p.label}
        placeholder={p.label}
        value={value}
        disabled={!draft.ready}
        aria-autocomplete="list"
        aria-controls={offers.length ? `${id}-offers` : undefined}
        aria-activedescendant={offers.length ? `${id}-${at}` : undefined}
        onChange={(e) => {
          write(e.target.value);
          look(e.target);
        }}
        onBlur={() => setFind(null)}
        onKeyDown={keys}
        onPaste={(e) => {
          if (!e.clipboardData.files.length) return;
          e.preventDefault();
          void add(e.clipboardData.files);
        }}
      />
      {files.length > 0 && (
        <ul className="chat-attached">
          {files.map((f) => (
            <li key={f.key} aria-busy={!f.file}>
              <Paperclip aria-hidden="true" />
              <bdi>{f.name}</bdi>
              {!f.file && <span className="muted small">{t("Uploading")}</span>}
              <button type="button" className="icon-button" aria-label={t("Remove {file}", { file: f.name })} onClick={() => setFiles(files.filter((x) => x !== f))}>
                <X aria-hidden="true" />
              </button>
            </li>
          ))}
        </ul>
      )}
      <RefusalText error={error} />
      <div className="composer-tools">
        <input ref={picker} type="file" multiple hidden onChange={(e) => {
          void add([...(e.target.files ?? [])]);
          e.target.value = "";
        }} />
        <button type="button" className="icon-button" aria-label={t("Attach files")} title={t("Attach files")} onClick={() => picker.current?.click()}>
          <Paperclip aria-hidden="true" />
        </button>
        <EmojiPicker label={t("Insert an emoji")} onPick={(e) => insert(e)}>
          <Smile aria-hidden="true" />
        </EmojiPicker>
        {p.decisions !== false && (
          <button type="button" className="icon-button" aria-label={t("Ask for a decision")} title={t("Ask for a decision")} aria-haspopup="dialog" onClick={() => setAsking("decision")}>
            <CircleHelp aria-hidden="true" />
          </button>
        )}
        <button type="button" className="icon-button" aria-label={t("Urgent message")} title={t("Urgent: also reaches people who are off, if they allow it")} aria-pressed={urgent} onClick={() => setUrgent(!urgent)}>
          <Siren aria-hidden="true" />
        </button>
        {p.inThread && (
          <label className="small also">
            <input type="checkbox" checked={also} onChange={(e) => setAlso(e.target.checked)} /> {t("Also in the channel")}
          </label>
        )}
        <span className="send">
          {ready && <Menu className="icon-button" button={<><CalendarClock aria-hidden="true" /><span className="unseen">{t("Send later")}</span></>} choices={choices} />}
          <button type="button" className="button primary" disabled={!ready} onClick={send}>
            <SendHorizontal aria-hidden="true" className="flip" />
            {t("Send")}
          </button>
        </span>
      </div>
      <Dialog open={asking === "decision"} label={t("Ask for a decision")} onClose={() => setAsking(null)} wide>
        <AskDecision conversation={p.conversation} onClose={() => setAsking(null)} />
      </Dialog>
      <Dialog open={asking === "time"} label={t("Send later")} onClose={() => setAsking(null)}>
        <form
          className="form"
          onSubmit={(e) => {
            e.preventDefault();
            const when = new Date(String(new FormData(e.currentTarget).get("when"))).getTime();
            if (when) later(when);
          }}
        >
          <div className="field">
            <label htmlFor={`${id}-when`}>{t("When, in your own time")}</label>
            <input id={`${id}-when`} name="when" type="datetime-local" required />
          </div>
          <div className="end">
            <button type="submit" className="button primary">
              {t("Send later")}
            </button>
          </div>
        </form>
      </Dialog>
    </div>
  );
}
