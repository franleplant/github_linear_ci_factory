// How every page is laid out, so that the same thing is in the same place in all areas (NAV-1).
import { useQueries } from "@tanstack/react-query";
import { ChevronRight, Link2 } from "lucide-react";
import { type ReactNode, type RefObject, Suspense, useEffect, useState } from "react";
import { Link, useLocation } from "react-router";
import { org } from "../api/client";
import { t } from "../text";
import { useCommand } from "./commands";
import { Trace, canTrace } from "./trace";
import { useHeading } from "./arrival";
import { Wish, WishTrouble, hasWish } from "./wish";
import { Follow, canFollow } from "./follow";
import { Save } from "./save";
import { Notice, Waiting } from "./states";
import { type Connection, Reference, addressOf, useAreas } from "./things";
import { toast } from "./toast";

export type Crumb = { name: string; to: string };

function useTitle(title: string): void {
  useEffect(() => {
    document.title = [title, org(), "Plumbline"].filter(Boolean).join(" · ");
  }, [title]);
}

function Crumbs(p: { crumbs: Crumb[] }) {
  return (
    <nav className="crumbs" aria-label={t("Where this is")}>
      {p.crumbs.map((c) => (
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

/** A page of an area: a list, settings, or anything that is not one object. */
export function Page(p: { title: string; crumbs?: Crumb[]; actions?: ReactNode; tabs?: ReactNode; wide?: boolean; children: ReactNode }) {
  useTitle(p.title);
  const title = useHeading(p.title);
  return (
    <div className="page" data-wide={p.wide}>
      <header>
        <div>
          {p.crumbs && <Crumbs crumbs={p.crumbs} />}
          <h1 ref={title} tabIndex={-1}>
            <bdi>{p.title}</bdi>
          </h1>
        </div>
        {p.actions && <div className="actions">{p.actions}</div>}
      </header>
      {p.tabs}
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
    const seen = new IntersectionObserver(([e]) => e && setGone(!e.isIntersecting && e.boundingClientRect.top < 0));
    if (title.current) seen.observe(title.current);
    return () => seen.disconnect();
  }, [title]);
  return gone;
}

/**
 * The page of one object. Its state is under its title, what can be done with it is at the top
 * end, facts and connections are at the side, and its conversation is at the bottom.
 */
export function ObjectPage(p: {
  /** As in events: `ticket:k3f9`. */
  subject: string;
  /** What to show as its id, where the one in `subject` is long. */
  id?: string;
  title: string;
  crumbs: Crumb[];
  status?: ReactNode;
  /** Short facts beside the state. */
  facts?: ReactNode;
  actions?: ReactNode;
  tabs?: ReactNode;
  side?: ReactNode;
  /** Title, state and tabs stay in view, for a page people read far down. */
  sticky?: boolean;
  /** For code and tables: all the width there is, and nothing at the side. */
  wide?: boolean;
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
  useCommand({ id: "copy-link", name: t("Copy link"), keys: "y", icon: <Link2 aria-hidden="true" />, run: copy });
  return (
    <article className="page object" data-sticky={p.sticky} data-wide={p.wide}>
      {p.sticky && gone && (
        // Only seen on small screens, and says again what the header does.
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
      <header>
        <div>
          <Crumbs crumbs={p.crumbs} />
          <h1 ref={title} tabIndex={-1}>
            <bdi>{p.title}</bdi>
          </h1>
          <div className="facts">
            {p.status}
            <button type="button" className={id ? "subject mono" : "subject"} onClick={copy} title={t("Copy link")}>
              {id}
              <Link2 aria-hidden="true" />
              <span className={id ? "unseen" : undefined}>{t("Copy link")}</span>
            </button>
            {p.facts}
            {canFollow(p.subject) && <Follow subject={p.subject} />}
            <Save subject={p.subject} />
          </div>
        </div>
        {p.actions && <div className="actions">{p.actions}</div>}
        {p.sticky && p.tabs}
      </header>
      {!p.sticky && p.tabs}
      <div className="columns" data-alone={p.wide}>
        <div className="main">
          {Asked && (Discussion || kind === "pull") && (
            <Suspense fallback={null}>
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
        {!p.wide && (
          <aside aria-label={t("Details")}>
            {hasWish(p.subject) && <WishTrouble subject={p.subject} />}
            {p.side}
            {hasWish(p.subject) && <Wish subject={p.subject} />}
            {canTrace(p.subject) && <Trace subject={p.subject} />}
            <Connected subject={p.subject} />
          </aside>
        )}
      </div>
    </article>
  );
}

/** `id` is for links to it from elsewhere on the page. */
export function Section(p: { title: string; id?: string; actions?: ReactNode; children: ReactNode }) {
  return (
    <section id={p.id}>
      <header>
        <h2>{p.title}</h2>
        {p.actions}
      </header>
      {p.children}
    </section>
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
          <dd>{value}</dd>
        </div>
      ))}
    </dl>
  );
}

/** The ticket and goal that a question is for, and what waits for an answer (FAC-8). Nothing if nothing is known. */
export function AskedFor(p: { of: { ticket?: string | null; within?: string | null; goal?: string | null; waits?: string[] } }) {
  const { ticket, within, goal } = p.of;
  const waits = (p.of.waits ?? []).filter((w) => w !== ticket);
  const facts: [string, ReactNode][] = [];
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
