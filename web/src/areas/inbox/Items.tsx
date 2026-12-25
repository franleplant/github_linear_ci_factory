// What reached you, one item for each object (NAV-3). Each row answers to the keyboard: J and K
// move, Enter opens, D clears, L puts off for later and B brings back.
import { AlarmClock, Check, CircleHelp, Inbox as InboxIcon, Undo2 } from "lucide-react";
import { type KeyboardEvent, useRef, useState } from "react";
import { Link, useSearchParams } from "react-router";
import { type Refused, useRead, useStart } from "../../api/client";
import type { InboxItem, InboxPart, NoticeKind, Notification } from "../../api/ops.gen";
import { fromServer, moment, plural, t } from "../../text";
import { By, Dialog, Loaded, More, Notice, References, Rows, StatusMark, Time, toast, useCommand, useKind } from "../../ui";
import { Why, kinds } from "./words";

type Doing = { clear: (item: InboxItem) => void; putOff: (item: InboxItem) => void; bringBack: (item: InboxItem) => void };

function Said(p: { n: Notification; about: string }) {
  const { n } = p;
  return (
    <span className="inbox-said finger">
      <span dir="auto">{fromServer(n.what)}</span>
      {n.times > 1 && <span className="muted">{plural(n.times, { one: "{n} time", other: "{n} times" })}</span>}
      {n.by && <By of={n.by} />}
    </span>
  );
}

const SHOWN = 3;
/** So many things that happened alike, such as many agents handed over at once, are one row. */
const ALIKE = 3;
/** The same for all that happened alike: one thing, that waits for nothing, by the same member, to objects of one kind. */
function news(i: InboxItem): string | undefined {
  const [n, more] = i.notifications;
  return n && !more && !n.waits && !i.same_as ? JSON.stringify([i.about.split(":")[0], n.what, n.by?.member]) : undefined;
}
/** Which row each item is on that has none of its own: the question it repeats, or the first of those that happened alike. */
function rows(items: InboxItem[]): Map<string, string> {
  const on = new Map<string, string>();
  const alike = new Map<string, InboxItem[]>();
  for (const i of items) {
    if (i.same_as && items.some((x) => x.about === i.same_as)) on.set(i.about, i.same_as);
    const key = news(i);
    if (key) alike.set(key, [...(alike.get(key) ?? []), i]);
  }
  for (const [first, ...others] of alike.values()) if (first && others.length + 1 >= ALIKE) for (const o of others) on.set(o.about, first.about);
  return on;
}

function Item(p: { item: InboxItem; others: InboxItem[]; part: InboxPart; onHere: () => void; doing: Doing }) {
  const { item, part, doing } = p;
  const { kind, id } = useKind(item.about);
  const [all, setAll] = useState(false);
  const [listed, setListed] = useState(false);
  const alike = p.others.filter((i) => !i.same_as);
  const same = p.others.length - alike.length;
  const Icon = kind?.icon ?? CircleHelp;
  const waits = part !== "done" && item.notifications.some((n) => n.waits);
  const lines = all ? item.notifications : item.notifications.slice(0, SHOWN);
  const more = item.notifications.length - lines.length;
  const first = item.notifications[0];
  const title = (
    <span className="name" dir="auto">
      {item.title ?? id}
    </span>
  );
  const act = (name: string, Shape: typeof Check, run: () => void, keys: string) => (
    <button type="button" className="icon-button" title={`${name} (${keys.toUpperCase()})`} onClick={run}>
      <Shape aria-hidden="true" />
      <span className="unseen">{t("{action}: {what}", { action: name, what: item.title ?? id })}</span>
    </button>
  );
  return (
    <li className="row inbox-item" data-about={item.about} onFocus={p.onHere}>
      <Icon aria-label={kind?.name} className="inbox-kind" />
      <div className="inbox-main">
        <div className="inbox-title">
          {kind ? (
            <Link className="row-main" to={kind.to(id)}>
              {title}
            </Link>
          ) : (
            <span className="row-main">{title}</span>
          )}
          {waits && (
            <StatusMark mark="paused" tone="wait">
              {t("Waits for you")}
            </StatusMark>
          )}
        </div>
        <ul className="inbox-lines">
          {lines.map((n) => (
            <li key={`${n.at} ${n.what}`}>
              <Said n={n} about={item.about} />
            </li>
          ))}
        </ul>
        {alike.length > 0 && (
          <>
            <button type="button" className="inline-choice inbox-more small" aria-expanded={listed} onClick={() => setListed(!listed)}>
              {plural(alike.length, { one: "{n} more like this", other: "{n} more like this" })}
            </button>
            {listed && <References subjects={alike.map((i) => i.about)} />}
          </>
        )}
        {same > 0 && (
          <p className="small">
            {plural(same, { one: "{n} more asks the same.", other: "{n} more ask the same." })} <Link to="/home">{t("Answer them together")}</Link>
          </p>
        )}
        {more > 0 && (
          <button type="button" className="inline-choice inbox-more small" onClick={() => setAll(true)}>
            {plural(more, { one: "{n} earlier", other: "{n} earlier" })}
          </button>
        )}
      </div>
      <span className="row-end">
        <span className="meta inbox-why">
          {part === "done" && !item.by_hand ? t("Dealt with elsewhere") : first && <Why why={first.why} about={item.about} />}
          {part === "later" && item.until ? (
            <span>
              {t("Back")} <Time at={item.until} />
            </span>
          ) : (
            <Time at={part === "done" && item.done ? item.done : (first?.at ?? item.at)} />
          )}
        </span>
        <span className="row-actions">
          {part === "open" ? (
            <>
              {act(t("Put off"), AlarmClock, () => doing.putOff(item), "l")}
              {act(t("Clear"), Check, () => doing.clear(item), "d")}
            </>
          ) : (
            <>
              {(part === "later" || item.by_hand) && act(t("Bring back"), Undo2, () => doing.bringBack(item), "b")}
              {part === "later" && act(t("Clear"), Check, () => doing.clear(item), "d")}
            </>
          )}
        </span>
      </span>
    </li>
  );
}

const at = (days: number, hour: number): number => {
  const d = new Date();
  d.setDate(d.getDate() + days);
  d.setHours(hour, 0, 0, 0);
  return d.getTime();
};
/** Times people mean, in their own time zone. */
function times(): { name: string; at: number }[] {
  const now = new Date();
  const monday = (8 - now.getDay()) % 7 || 7;
  return [
    { name: t("In an hour"), at: now.getTime() + 3_600_000 },
    ...(now.getHours() < 17 ? [{ name: t("This evening"), at: at(0, 18) }] : []),
    { name: t("Tomorrow morning"), at: at(1, 9) },
    ...(monday > 1 ? [{ name: t("Next Monday"), at: at(monday, 9) }] : []),
  ];
}

/** When it should come back. The arrow keys and the first letters of a time choose it. */
function PutOff(p: { item: InboxItem | null; onClose: () => void; onPick: (item: InboxItem, until: number) => void }) {
  const [problem, setProblem] = useState("");
  const list = useRef<HTMLDivElement>(null);
  const move = (e: KeyboardEvent) => {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    const all = [...(list.current?.querySelectorAll("button") ?? [])];
    const next = all[all.indexOf(document.activeElement as HTMLButtonElement) + (e.key === "ArrowDown" ? 1 : -1)];
    if (next) e.preventDefault();
    next?.focus();
  };
  const { item } = p;
  return (
    <Dialog open={item !== null} label={t("Put off until")} onClose={p.onClose}>
      <div className="inbox-times" ref={list} onKeyDown={move}>
        {item &&
          times().map((x, i) => (
            <button key={x.name} type="button" className="option" autoFocus={i === 0} onClick={() => p.onPick(item, x.at)}>
              {x.name} <span className="muted small">{moment(x.at, { weekday: "short", hour: "numeric", minute: "2-digit" })}</span>
            </button>
          ))}
      </div>
      <form
        className="inbox-time"
        onSubmit={(e) => {
          e.preventDefault();
          const until = new Date(String(new FormData(e.currentTarget).get("until"))).getTime();
          if (!(until > Date.now())) setProblem(t("Choose a time that is still to come."));
          else if (item) p.onPick(item, until);
        }}
      >
        <label className="field">
          <span className="label">{t("Another time")}</span>
          <input name="until" type="datetime-local" required />
        </label>
        <button type="submit" className="button">
          {t("Put off")}
        </button>
        {problem && (
          <p className="refusal" role="alert">
            {problem}
          </p>
        )}
      </form>
    </Dialog>
  );
}

function Nothing(p: { part: InboxPart; filtered: boolean }) {
  if (p.filtered) return <Notice title={t("Nothing of this kind")} />;
  if (p.part === "later")
    return (
      <Notice title={t("Nothing is put off")} icon={AlarmClock}>
        <p>{t("Put something off, and it waits here until its time. It comes back sooner if you are asked for something new.")}</p>
      </Notice>
    );
  if (p.part === "done")
    return (
      <Notice title={t("Nothing was cleared yet")} icon={Check}>
        <p>{t("What you clear, and what was dealt with elsewhere, stays here for 90 days.")}</p>
      </Notice>
    );
  return (
    <Notice title={t("Nothing needs you")} icon={InboxIcon}>
      <p>{t("Requests, decisions, and news of what you follow arrive here. What is dealt with elsewhere leaves by itself.")}</p>
    </Notice>
  );
}

/** One page of a part. Its `seen` goes with what is cleared, so nothing unseen is cleared with it. */
function PageOf(p: { part: InboxPart; kind: NoticeKind | undefined; after: string | null; first: boolean; last: boolean; onMore: (next: string) => void }) {
  const read = useRead("inbox.list", { part: p.part, kind: p.kind ?? null, after: p.after });
  const start = useStart();
  const [gone, setGone] = useState<ReadonlySet<string>>(new Set());
  const [here, setHere] = useState<string>();
  const [later, setLater] = useState<InboxItem | null>(null);
  const list = useRef<HTMLDivElement>(null);
  // It is a new item once something was added to it.
  const name = (i: InboxItem) => `${i.about} ${i.notifications[0]?.at ?? 0} ${i.part}`;
  const left = (read.data?.items ?? []).filter((i) => !gone.has(name(i)));
  // The same question from several is there once, like what happened to many at once, and what is done with it is done with all of them.
  const on = rows(left);
  const items = left.filter((i) => !on.has(i.about));
  const withSame = (item: InboxItem) => [item, ...left.filter((i) => on.get(i.about) === item.about)];
  const all = (item: InboxItem) => withSame(item).map((i) => i.about);

  /** Takes a row away at once, and moves on to the next one. */
  const take = (item: InboxItem, doing: Promise<unknown>, said: string) => {
    const i = items.findIndex((x) => x.about === item.about);
    const next = items[i + 1] ?? items[i - 1];
    const had = document.activeElement?.closest(".inbox-item, .overlay");
    const names = withSame(item).map(name);
    const about = all(item);
    setGone((g) => new Set([...g, ...names]));
    const back = () => setGone((g) => new Set([...g].filter((x) => !names.includes(x))));
    if (had) setTimeout(() => list.current?.querySelector<HTMLElement>(`[data-about="${CSS.escape(next?.about ?? "")}"] .row-main`)?.focus());
    doing.then(
      () =>
        toast({
          text: said,
          undo: () => {
            back();
            void start("inbox.bring_back", { about }).catch((e: Refused) => toast({ text: e.refusal.message, problem: true }));
          },
        }),
      (e: Refused) => {
        back();
        toast({ text: e.refusal.message, problem: true });
      },
    );
  };
  const doing: Doing = {
    clear: (i) => take(i, start("inbox.clear", { about: all(i), seen: read.data?.seen ?? 0 }), t("Cleared")),
    putOff: setLater,
    bringBack: (i) => {
      const names = withSame(i).map(name);
      setGone((g) => new Set([...g, ...names]));
      start("inbox.bring_back", { about: all(i) }).then(
        () => toast({ text: t("It is back in your inbox") }),
        (e: Refused) => {
          setGone((g) => new Set([...g].filter((x) => !names.includes(x))));
          toast({ text: e.refusal.message, problem: true });
        },
      );
    },
  };
  const chosen = items.find((i) => i.about === here) ?? (p.first ? items[0] : undefined);
  const key = (does: boolean, id: string, label: string, keys: string, run: (i: InboxItem) => void) =>
    does && chosen && (p.first || chosen.about === here) ? { id: `inbox:${id}`, name: label, keys, run: () => run(chosen) } : null;
  useCommand(key(p.part !== "done", "clear", t("Clear"), "d", doing.clear));
  useCommand(key(p.part === "open", "put-off", t("Put off"), "l", doing.putOff));
  useCommand(key(p.part === "later" || (p.part === "done" && chosen?.by_hand === true), "bring-back", t("Bring back"), "b", doing.bringBack));

  return (
    <Loaded read={read}>
      {(page) => (
        <div ref={list}>
          {items.length > 0 ? (
            <Rows label={t("Inbox")}>
              {items.map((i) => (
                <Item key={i.about} item={i} others={withSame(i).slice(1)} part={p.part} onHere={() => setHere(i.about)} doing={doing} />
              ))}
            </Rows>
          ) : (
            p.first && !page.next && <Nothing part={p.part} filtered={p.kind !== undefined} />
          )}
          {p.last && <More next={page.next} busy={read.isFetching} onMore={() => page.next && p.onMore(page.next)} />}
          <PutOff
            item={later}
            onClose={() => setLater(null)}
            onPick={(item, until) => {
              setLater(null);
              take(item, start("inbox.put_off", { about: all(item), until }), t("Put off"));
            }}
          />
        </div>
      )}
    </Loaded>
  );
}

/** Takes everything away that was seen. */
export function ClearAll() {
  const start = useStart();
  // The first page says whether there is anything.
  const read = useRead("inbox.list", { part: "open", kind: null, after: null });
  if (!read.data?.items.length) return null;
  const { seen } = read.data;
  const failed = (e: Refused) => toast({ text: e.refusal.message, problem: true });
  const run = () =>
    void start("inbox.clear", { seen }).then(({ changed }) => {
      const undo = () => void start("inbox.bring_back", { about: changed }).catch(failed);
      if (changed.length) toast({ text: plural(changed.length, { one: "{n} item cleared", other: "{n} items cleared" }), undo });
    }, failed);
  return (
    <button type="button" className="button" onClick={run}>
      <Check aria-hidden="true" />
      {t("Clear all")}
    </button>
  );
}

export function Items(p: { part: InboxPart }) {
  const [query, setQuery] = useSearchParams();
  const names = kinds();
  const asked = query.get("kind") ?? "";
  const kind = asked in names ? (asked as NoticeKind) : undefined;
  const [pages, setPages] = useState<(string | null)[]>([null]);
  return (
    <>
      <label className="inbox-filter">
        <span className="muted small">{t("Show")}</span>
        <select
          className="inline-select"
          value={kind ?? ""}
          onChange={(e) => {
            setPages([null]);
            setQuery(e.target.value ? { kind: e.target.value } : {}, { replace: true });
          }}
        >
          <option value="">{t("Everything")}</option>
          {Object.entries(names).map(([value, x]) => (
            <option key={value} value={value}>
              {x.name}
            </option>
          ))}
        </select>
      </label>
      <div className="inbox-pages">
        {pages.map((after, i) => (
          <PageOf key={after ?? ""} part={p.part} kind={kind} after={after} first={i === 0} last={i === pages.length - 1} onMore={(next) => setPages([...pages, next])} />
        ))}
      </div>
    </>
  );
}
