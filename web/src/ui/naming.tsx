// A text field of several lines that offers people after an @, and tickets and other things after a #.
import { AtSign } from "lucide-react";
import { type KeyboardEvent, type ReactNode, type TextareaHTMLAttributes, useRef, useState } from "react";
import { useAll, useRead } from "../api/client";
import { t } from "../text";
import { NAMED_IN_TEXT, asWritten, mention } from "./find";
import { useKinds } from "./things";
import { Avatar, EVERYONE } from "./who";

export type Offer = { key: string; insert: string; name: string; note?: string; icon: ReactNode };
export type Naming = { sign: string; text: string; from: number };

/** What is being named where the cursor is, if it is after one of these signs. */
export function namingAt(e: HTMLTextAreaElement, signs: string): Naming | null {
  const before = e.value.slice(0, e.selectionStart);
  const m = new RegExp(`(?:^|[\\s(])([${signs}])([\\p{L}\\p{N}_-]*)$`, "u").exec(before);
  return m ? { sign: m[1] ?? "", text: m[2] ?? "", from: before.length - (m[2]?.length ?? 0) - 1 } : null;
}

/** Tickets and other things by a word of theirs, after a #. */
export function useThings(find: Naming | null): Offer[] {
  const kinds = useKinds();
  // A number alone is more often a number than a name.
  const words = find?.sign === "#" && find.text.length > 1 && /\p{L}/u.test(find.text) ? find.text : "";
  // The first page is enough, because another word of the title finds the rest.
  const found = useRead("search.find", { text: words, kinds: NAMED_IN_TEXT, limit: 8 }, words !== "");
  return (words && found.data ? found.data.items : []).map((f) => {
    const kind = kinds.find((k) => f.subject.startsWith(`${k.kind}:`));
    return { key: f.subject, insert: asWritten(f.subject), name: f.title, note: kind?.name ?? "", icon: kind && <kind.icon aria-hidden="true" /> };
  });
}
/** People, agents and teams, and what else a place adds. What begins with the text comes first. */
export function usePeople(find: Naming | null, more: Offer[] = [], always = false): Offer[] {
  const wanted = always || find?.sign === "@";
  const members = useAll("access.members", EVERYONE, wanted);
  const teams = useAll("access.teams", {}, wanted);
  if (find?.sign !== "@") return [];
  const text = find.text.toLowerCase();
  const people = members.data?.items.filter((m) => m.active) ?? [];
  const all: Offer[] = [
    ...people.map((m) => ({ key: m.id, insert: mention(m, people), name: m.name, note: m.kind === "agent" ? t("Agent") : "", icon: <Avatar member={m} /> })),
    ...(teams.data?.items ?? []).map((x) => ({ key: x.scope, insert: `@${x.scope.slice("team:".length)}`, name: x.name, note: t("Team"), icon: <AtSign aria-hidden="true" /> })),
    ...more,
  ];
  const starts = (o: Offer) => [o.name, o.insert.slice(1)].some((x) => x.toLowerCase().startsWith(text));
  const has = (o: Offer) => o.name.toLowerCase().includes(text);
  return [...all.filter(starts), ...all.filter((o) => !starts(o) && has(o))].slice(0, 8);
}

export function Offers(p: { id: string; offers: Offer[]; at: number; setAt: (n: number) => void; choose: (o: Offer) => void; below?: boolean }) {
  if (p.offers.length === 0) return null;
  return (
    <div role="listbox" id={`${p.id}-offers`} aria-label={t("Suggestions")} className="popover offers" data-below={p.below}>
      {p.offers.map((o, i) => (
        <div
          key={o.key}
          id={`${p.id}-${i}`}
          role="option"
          aria-selected={i === p.at}
          className="option"
          onPointerMove={() => p.setAt(i)}
          onPointerDown={(e) => {
            e.preventDefault();
            p.choose(o);
          }}
        >
          {o.icon}
          <span dir="auto">{o.name}</span>
          {o.note && <span className="muted small">{o.note}</span>}
        </div>
      ))}
    </div>
  );
}

/** Like a `textarea`, and keeps its own text in the same way. */
export function NamingArea(p: TextareaHTMLAttributes<HTMLTextAreaElement> & { id: string }) {
  const box = useRef<HTMLTextAreaElement>(null);
  const [find, setFind] = useState<Naming | null>(null);
  const [at, setAt] = useState(0);
  const things = useThings(find);
  const people = usePeople(find);
  const offers = find?.sign === "#" ? things : people;
  const look = () => {
    // What is filled in again was not typed just now.
    const now = box.current && document.activeElement === box.current ? namingAt(box.current, "@#") : null;
    setFind(now);
    setAt(0);
  };
  const choose = (o: Offer | undefined) => {
    const e = box.current;
    if (!e || !o || !find) return;
    e.setRangeText(`${o.insert} `, find.from, e.selectionStart, "end");
    // Whoever listens to what is typed hears of this too.
    e.dispatchEvent(new Event("input", { bubbles: true }));
    setFind(null);
  };
  const keys = (e: KeyboardEvent) => {
    if (e.nativeEvent.isComposing || !offers.length) return;
    if (e.key === "ArrowDown") setAt((at + 1) % offers.length);
    else if (e.key === "ArrowUp") setAt((at - 1 + offers.length) % offers.length);
    else if ((e.key === "Enter" && !e.ctrlKey && !e.metaKey) || e.key === "Tab") choose(offers[at]);
    else if (e.key === "Escape") setFind(null);
    else return;
    e.preventDefault();
    // Escape closes the list and not the dialog around it.
    e.stopPropagation();
  };
  return (
    <div className="naming" onKeyDownCapture={keys}>
      <textarea
        {...p}
        ref={box}
        aria-autocomplete="list"
        aria-controls={offers.length ? `${p.id}-offers` : undefined}
        aria-activedescendant={offers.length ? `${p.id}-${at}` : undefined}
        onInput={look}
        onBlur={() => setFind(null)}
      />
      <Offers id={p.id} offers={offers} at={at} setAt={setAt} choose={choose} below />
    </div>
  );
}
