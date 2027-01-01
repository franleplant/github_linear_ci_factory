// How every page is laid out, so that the same thing is in the same place in all areas (NAV-1).
import { useQueries } from "@tanstack/react-query";
import { ChevronLeft, ChevronRight, Ellipsis, Link2, PanelRight, TriangleAlert } from "lucide-react";
import { type ReactNode, type RefObject, Suspense, useEffect, useId, useMemo, useRef, useState } from "react";
import { Link, useLocation, useNavigate } from "react-router";
import { org } from "../api/client";
import { t } from "../text";
import { useCommand } from "./commands";
import { Trace, canTrace } from "./trace";
import { useHeading } from "./arrival";
import { Wish, WishTrouble, hasWish } from "./wish";
import { Follow, canFollow } from "./follow";
import { Save } from "./save";
import { setPrefs, usePrefs } from "./prefs";
import { useSettled } from "./settled";
import { Notice, Waiting } from "./states";
import { type Connection, Reference, addressOf, useAreas } from "./things";
import { Tip } from "./tip";
import { toast } from "./toast";
import { called, here, isForm, onTheWay, pageOf, shapesOf } from "./trail";
import { NamesLead } from "./who";

export type Crumb = { name: string; to: string };

function useTitle(title: string, area?: string): void {
  useEffect(() => {
    document.title = [title, org(), "Plumbline"].filter(Boolean).join(" · ");
    const at = here();
    if (at && !(isForm(at.to) && !isForm(at.page))) called(at.page, title, area);
  }, [title, area]);
}

/** A short title is as large as a poster. A long one still fits above what it is about. */
const lengthOf = (title: string): string => (title.length <= 26 ? "short" : title.length <= 70 ? "some" : title.length <= 140 ? "long" : "endless");

/** The one before and the one after this in the list it was opened from, so that nobody goes back to go on. */
function Onward() {
  const stop = here();
  const go = useNavigate();
  const list = stop?.list ?? [];
  const at = list.findIndex((x) => x.to === stop?.to || x.to === stop?.page);
  const before = at > 0 ? list[at - 1] : undefined;
  const after = at >= 0 ? list[at + 1] : undefined;
  const open = (x: { to: string; name: string }) => () => {
    called(x.to, x.name);
    void go(x.to, { replace: true });
  };
  useCommand(before ? { id: "onward:before", name: t("Previous in the list"), keys: "[", icon: <ChevronLeft aria-hidden="true" />, run: open(before) } : null);
  useCommand(after ? { id: "onward:after", name: t("Next in the list"), keys: "]", icon: <ChevronRight aria-hidden="true" />, run: open(after) } : null);
  if (!before && !after) return null;
  return (
    <div className="onward">
      <button type="button" className="icon-button" disabled={!before} aria-label={t("Previous in the list")} title={before?.name} onClick={before && open(before)}>
        <ChevronLeft aria-hidden="true" className="flip" />
      </button>
      <button type="button" className="button quiet" disabled={!after} title={after?.name} onClick={after && open(after)}>
        {t("Next")}
        <ChevronRight aria-hidden="true" className="flip" />
      </button>
    </div>
  );
}

function Crumbs(p: { crumbs: Crumb[] }) {
  const areas = useAreas();
  const shapes = useMemo(() => shapesOf(areas), [areas]);
  // An area is known by its color, and what someone came through is on screen already.
  const crumbs = p.crumbs.filter((c) => !areas.some((a) => c.to === `/${a.path}` || (c.name === a.name && pageOf(c.to, shapes) === `/${a.path}`)) && !onTheWay(c.to, shapes));
  if (crumbs.length === 0) return null;
  return (
    <nav className="crumbs" aria-label={t("Where this is")}>
      {crumbs.map((c) => (
        <span key={c.to}>
          <Link to={c.to} dir="auto">
            {c.name}
          </Link>
          <ChevronRight aria-hidden="true" className="flip" />
        </span>
      ))}
    </nav>
  );
}

/**
 * What can be done here now and then, behind one button. Its keys and its place in the command menu
 * work while it is closed. With "Show everything right away" it is all beside the main action.
 */
export function Rest(p: { label?: string; children: ReactNode }) {
  const { full } = usePrefs();
  const [open, setOpen] = useState(false);
  const id = useId();
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    // What it opens, such as a dialog, is not in it and keeps it as it is.
    const away = (e: PointerEvent) => !box.current?.contains(e.target as Node) && setOpen(false);
    document.addEventListener("pointerdown", away);
    return () => document.removeEventListener("pointerdown", away);
  }, [open]);
  if (full) return p.children;
  return (
    <div
      ref={box}
      className="page-rest"
      onKeyDown={(e) => {
        if (e.key !== "Escape" || !open || !box.current?.contains(e.target as Node)) return;
        e.stopPropagation();
        setOpen(false);
        box.current.querySelector("button")?.focus();
      }}
    >
      <button type="button" className="icon-button" aria-label={p.label ?? t("More actions")} title={p.label ?? t("More actions")} aria-expanded={open} aria-controls={id} onClick={() => setOpen(!open)}>
        <Ellipsis aria-hidden="true" />
      </button>
      <div id={id} className="page-rest-list" hidden={!open}>
        {p.children}
      </div>
    </div>
  );
}

/** A page of an area: a list, settings, or anything that is not one object. */
export function Page(p: { title: string; crumbs?: Crumb[]; /** The one that people come for, or two. */ actions?: ReactNode; /** All others, one click away. */ more?: ReactNode; tabs?: ReactNode; wide?: boolean; /** What it is about, under its title. */ facts?: ReactNode; /** Whose color it has, if it is about something of another area. */ area?: string | undefined; children: ReactNode }) {
  useTitle(p.title, p.area);
  const title = useHeading(p.title);
  const page = useRef<HTMLDivElement>(null);
  useSettled(page);
  return (
    <div ref={page} className="page" data-wide={p.wide} data-area={p.area}>
      {/* Where there is room, its name and its tabs are one line. */}
      <div className="head">
        <header className="band" data-length={lengthOf(p.title)}>
          <div>
            {p.crumbs && <Crumbs crumbs={p.crumbs} />}
            <h1 ref={title} tabIndex={-1}>
              <bdi>{p.title}</bdi>
            </h1>
            {p.facts && <div className="facts">{p.facts}</div>}
          </div>
        </header>
        {p.tabs}
      </div>
      {/* It stands at the bottom, and comes before a list that may have no end for whoever goes on with Tab. */}
      <footer className="dock">
        <div className="actions">
          {p.actions}
          {p.more && <Rest>{p.more}</Rest>}
        </div>
        <Onward />
      </footer>
      {p.children}
    </div>
  );
}

export async function copyLink(subject: string, part?: string): Promise<void> {
  await navigator.clipboard.writeText(addressOf(org(), subject, part));
  toast({ text: t("Link copied") });
}

/** What other areas know is connected: the ticket of a pull request, its runs, its messages. */
function Connected(p: { subject: string }) {
  const sources = useAreas().flatMap((a) => (a.connected ? [{ area: a.path, get: a.connected }] : []));
  const answers = useQueries({
    queries: sources.map((s) => ({ queryKey: ["connected", s.area, p.subject], queryFn: () => s.get(p.subject), retry: false })),
  });
  const all: Connection[] = answers.flatMap((a) => a.data ?? []);
  if (all.length === 0) return null;
  const groups = [...new Set(all.map((c) => c.how))];
  return (
    <Side title={t("Connected")}>
      {groups.map((how) => (
        <div key={how} className="connected">
          <span className="muted small">{how}</span>
          {all
            .filter((c) => c.how === how)
            .map((c) => (
              <Reference key={c.subject} subject={c.subject} />
            ))}
        </div>
      ))}
    </Side>
  );
}

/** Whether the title has scrolled off the top, as it does on small screens. */
function useGone(title: RefObject<HTMLHeadingElement | null>): boolean {
  const [gone, setGone] = useState(false);
  useEffect(() => {
    const seen = new IntersectionObserver((all) => {
      // Several can come at once when the page was busy, the newest last.
      const e = all.at(-1);
      if (e) setGone(!e.isIntersecting && e.boundingClientRect.top < 0);
    });
    if (title.current) seen.observe(title.current);
    return () => seen.disconnect();
  }, [title]);
  return gone;
}

/** Stands on what is closed, and shows only while something in it is wrong. `parts.css` sees that. */
const Warns = () => (
  <span className="warns" title={t("Something in it is wrong")}>
    <TriangleAlert aria-hidden="true" />
    <span className="unseen">{t("Something in it is wrong")}</span>
  </span>
);

const roomBeside = () => matchMedia("(min-width: 721px)").matches;
/** Whether details are open. Where there is room beside the page, they stay as someone left them. */
function useDetails(wide: boolean | undefined, begin: boolean | undefined): [boolean, () => void] {
  const { full, details } = usePrefs();
  // On a phone they are a sheet over the page, which nobody wants to begin with.
  const [here, setHere] = useState(roomBeside() && (begin || full));
  // Beside code there is no room, so there it is opened each time.
  const [beside, setBeside] = useState(false);
  if (wide) return [beside, () => setBeside(!beside)];
  return !begin && roomBeside() ? [details, () => setPrefs({ details: !details })] : [here, () => setHere(!here)];
}

/**
 * The page of one object. It shows its title, its state, what someone has to do about it, and what
 * it is. Everything else that is known about it, and what is rarely done with it, is behind Details.
 */
export function ObjectPage(p: {
  /** As in events: `ticket:k3f9`. */
  subject: string;
  /** What to show as its id, where the one in `subject` is long. */
  id?: string;
  title: string;
  crumbs: Crumb[];
  status?: ReactNode;
  /** Beside the state: only what changes what someone does next. */
  facts?: ReactNode;
  /** The next step, or two to choose from. */
  actions?: ReactNode;
  /** Everything else that can be done with it. It is in the details. */
  more?: ReactNode;
  /** The details hold what people wait for an answer to, such as comments on a document, so they start open. */
  begin?: boolean;
  /** Opens the details whenever it goes up, for something on the page that is explained in them. */
  reveal?: number;
  /** What someone has to act on. It comes first, and is never folded away. */
  needs?: ReactNode;
  tabs?: ReactNode;
  side?: ReactNode;
  /** Title, state and tabs stay in view, for a page people read far down. */
  sticky?: boolean;
  /** For code and tables: all the width there is, and nothing at the side. */
  wide?: boolean;
  /** The page says itself whether anybody still wants it. */
  wished?: boolean;
  /** The page shows the conversation itself, or on another tab. */
  quiet?: boolean;
  children?: ReactNode;
}) {
  useTitle(p.title);
  const kind = p.subject.slice(0, p.subject.indexOf(":"));
  // Nobody says or types a long one, so it is only a link.
  const own = p.subject.slice(kind.length + 1);
  const id = p.id ?? (own.length <= 8 ? own : undefined);
  const Asked = useAreas().find((a) => a.asked)?.asked;
  const Discussion = useAreas().find((a) => a.discusses?.includes(kind))?.discussion;
  const copy = () => void copyLink(p.subject);
  const title = useHeading(p.title);
  const gone = useGone(title);
  const page = useRef<HTMLElement>(null);
  useSettled(page);
  const [open, toggle] = useDetails(p.wide, p.begin);
  useEffect(() => {
    if (p.reveal && !open) toggle();
  }, [p.reveal]);
  const details = useId();
  useCommand({ id: "details", name: open ? t("Close details") : t("Open details"), keys: ".", icon: <PanelRight aria-hidden="true" />, run: toggle });
  useCommand({ id: "copy-link", name: t("Copy link"), keys: "y", icon: <Link2 aria-hidden="true" />, run: copy });
  return (
    <article ref={page} className="page object" data-gone={gone} data-wide={p.wide}>
      <header className="band" data-length={lengthOf(p.title)}>
        <div>
          <Crumbs crumbs={p.crumbs} />
          <h1 ref={title} tabIndex={-1}>
            <bdi>{p.title}</bdi>
          </h1>
          <div className="facts">
            <NamesLead value>
              {p.status}
              {p.facts}
            </NamesLead>
          </div>
        </div>
      </header>
      {/* The next step is in the same place on every page, at the bottom. It is read before the rest. */}
      <footer className="dock">
        <div className="actions">{p.actions}</div>
        <Onward />
        <button type="button" className="button quiet details-button" aria-expanded={open} aria-controls={details} aria-keyshortcuts="." onClick={toggle}>
          <PanelRight aria-hidden="true" className="flip" />
          {t("Details")}
          <Warns />
        </button>
      </footer>
      {gone && (
        // Says again what the header does, once that has scrolled away.
        <div className="slim" inert>
          <div>
            <p dir="auto">{p.title}</p>
            <div className="facts">
              {p.status}
              {p.facts}
            </div>
          </div>
        </div>
      )}
      {p.tabs}
      <div className="columns" data-alone={!open || p.wide}>
        <div className="main">
          {p.needs}
          {hasWish(p.subject) && p.wished !== false && !p.wide && <WishTrouble subject={p.subject} />}
          {Asked && (Discussion || kind === "pull") && (
            // Nothing is shown for it, and yet the page knows that something is to come above the rest.
            <Suspense fallback={<span hidden data-state="loading" />}>
              <Asked subject={p.subject} />
            </Suspense>
          )}
          {p.children}
          {Discussion && !p.quiet && (
            <Section title={t("Discussion")}>
              {/* The rest of the page does not wait for it. */}
              <Suspense fallback={<Waiting />}>
                <Discussion subject={p.subject} />
              </Suspense>
            </Section>
          )}
        </div>
        {/* It is there while it is closed, so that keys and the command menu do what is in it. */}
        <aside id={details} aria-label={t("Details")} hidden={!open}>
          {hasWish(p.subject) && p.wished !== false && p.wide && <WishTrouble subject={p.subject} />}
          {p.side}
          <div className="stacked more-of">
            {p.more}
            <button type="button" className="button" onClick={copy}>
              <Link2 aria-hidden="true" />
              {t("Copy link")} {id && <span className="mono muted">{id}</span>}
            </button>
            {canFollow(p.subject) && <Follow subject={p.subject} />}
            <Save subject={p.subject} />
          </div>
          {hasWish(p.subject) && <Wish subject={p.subject} />}
          {canTrace(p.subject) && <Trace subject={p.subject} />}
          <Connected subject={p.subject} />
        </aside>
      </div>
    </article>
  );
}

/**
 * `id` is for links to it from elsewhere on the page. With `folded` only its title shows, and what it
 * comes to in `note`: for what answers a question that most who come here do not have.
 */
export function Section(p: { title: string; id?: string; /** What it means, behind a mark beside the title. */ about?: ReactNode; actions?: ReactNode; folded?: boolean; note?: ReactNode; children?: ReactNode }) {
  const { full } = usePrefs();
  const { hash } = useLocation();
  if (p.folded)
    return (
      <details id={p.id} className="folded" open={full || (p.id !== undefined && hash === `#${p.id}`)}>
        <summary>
          <h2>{p.title}</h2>
          {p.note !== undefined && p.note !== false && <span className="muted">{p.note}</span>}
          <Warns />
        </summary>
        <section>
          {p.actions && <div className="actions">{p.actions}</div>}
          {p.about && <p className="muted small">{p.about}</p>}
          {p.children}
        </section>
      </details>
    );
  return (
    <section id={p.id}>
      <header>
        <span className="labelled">
          <h2>{p.title}</h2>
          {p.about && <Tip>{p.about}</Tip>}
        </span>
        {p.note && <span className="noted muted">{p.note}</span>}
        {p.actions}
      </header>
      {p.children}
    </section>
  );
}

/** Within `more`: what most people never do with such an object. It keeps its place in the command menu. */
export function Rarely(p: { children: ReactNode }) {
  const { full } = usePrefs();
  return (
    <details className="rarely" open={full}>
      <summary>{t("Rarely needed")}</summary>
      <div className="stacked">{p.children}</div>
    </details>
  );
}

/** A block at the side of an object. */
export function Side(p: { title: string; children: ReactNode }) {
  return (
    <section className="side-block">
      <h2>{p.title}</h2>
      {p.children}
    </section>
  );
}

/** Names and values, such as "Priority: High". `named` says that people chose the names, so they are not translated. */
export function Facts(p: { facts: [string, ReactNode][]; named?: boolean }) {
  return (
    <dl className="fact-list">
      {p.facts.map(([name, value]) => (
        <div key={name}>
          <dt>{p.named ? <bdi>{name}</bdi> : name}</dt>
          <dd>
            <NamesLead value>{value}</NamesLead>
          </dd>
        </div>
      ))}
    </dl>
  );
}

/** The ticket and goal that a question is for, and what waits for an answer (FAC-8). Nothing if nothing is known. */
export function AskedFor(p: { of: { ticket?: string | null; case?: string | null; within?: string | null; goal?: string | null; waits?: string[] } }) {
  const { ticket, within, goal } = p.of;
  const waits = (p.of.waits ?? []).filter((w) => w !== ticket);
  const facts: [string, ReactNode][] = [];
  if (!ticket && p.of.case) facts.push([t("About"), <Reference key="case" subject={p.of.case} />]);
  if (ticket) facts.push([t("Asked for"), <Reference key="ticket" subject={ticket} />]);
  if (goal)
    facts.push([
      t("Goal"),
      <span key="goal">
        <span dir="auto">{goal}</span> {within && <Reference subject={within} plain />}
      </span>,
    ]);
  if (waits.length > 0)
    facts.push([
      t("Waits for the answer"),
      <span key="waits">
        {waits.map((w) => (
          <Reference key={w} subject={w} />
        ))}
      </span>,
    ]);
  return facts.length > 0 ? <Facts facts={facts} /> : null;
}

/**
 * A part of an object with its own permanent address: a comment, an evidence item, a log line
 * (NAV-9). Opening the address unfolds it, scrolls to it and marks it.
 */
export function Anchored(p: { subject: string; part: string; label: string; children: ReactNode }) {
  const here = decodeURIComponent(useLocation().hash.slice(1)) === p.part;
  return (
    <div
      id={p.part}
      className="anchored"
      data-here={here}
      ref={(e) => {
        if (here && e && !e.dataset.shown) {
          e.dataset.shown = "yes";
          // It may be folded away, such as what programs said, or what was settled.
          for (let fold = e.closest("details"); fold; fold = fold.parentElement?.closest("details") ?? null) fold.open = true;
          e.scrollIntoView({ block: "center" });
        }
      }}
    >
      {p.children}
      <button type="button" className="icon-button anchor" aria-label={t("Copy link to {what}", { what: p.label })} onClick={() => void copyLink(p.subject, p.part)}>
        <Link2 aria-hidden="true" />
      </button>
    </div>
  );
}

/** For an address inside an area that leads nowhere. Without it the page would be empty, which looks broken. */
export const Nowhere = () => (
  <Page title={t("Not here")}>
    <Notice title={t("There is no page at this address")}>
      <p>{t("Use the menu, or find what you were looking for.")}</p>
    </Notice>
  </Page>
);
