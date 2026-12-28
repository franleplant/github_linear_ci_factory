// The pages that someone came through, as edges beside the one that is open. See ui/trail.ts.
import { ChevronLeft, Search } from "lucide-react";
import { type MouseEvent, useMemo } from "react";
import { useNavigate } from "react-router";
import { t } from "../text";
import { useCommand } from "../ui";
import { type Beside, type Stop, called, here, isNamed, leaving, pageOf, parted, shapesOf, useNamed } from "../ui/trail";
import { useAreas } from "../ui/things";
import { areas } from "../areas";
import { type Place, placeOf, places } from "../places";

/** As many as are beside a page. Those before them are behind the first. */
const MOST = 4;

function useName(): (s: Stop) => string {
  const named = useNamed();
  const all = useAreas();
  return (s) => named(s.page)?.name ?? all.find((a) => a.path === s.area)?.name ?? t("Back");
}

/** Back in the browser's own way where that leads there, so that everything is as it was left. */
function useReturn(way: Stop[]): (s: Stop) => void {
  const go = useNavigate();
  return (s) => {
    const from = way.at(-1)?.at;
    if (s.at !== undefined && from !== undefined && s.at < from) void go(s.at - from);
    else void go(s.to);
  };
}

/** What the menu shows of the way, and how to go back to it from there. */
export function useBegan(way: Stop[]): { place: Place | undefined; back: (() => void) | undefined; edges: Stop[] } {
  const back = useReturn(way);
  const place = placeOf(`/${way[0]?.area ?? ""}`);
  const { began, edges } = parted(way, place && `/${place.leads.path}`);
  return { place, back: began && (() => back(began)), edges };
}

export function Spines(p: { way: Stop[]; edges: Stop[] }) {
  const back = useReturn(p.way);
  const name = useName();
  const named = useNamed();
  const all = useAreas();
  const before = p.edges.slice(-MOST);
  if (before.length === 0) return null;
  return (
    <nav className="spines" aria-label={t("Where you came from")}>
      {before.map((s, i) => {
        const area = named(s.page)?.area ?? s.area;
        // The one from the menu, if it is there.
        const Icon = places.find((x) => x.leads.path === area)?.icon ?? all.find((a) => a.path === area)?.icon;
        return (
          <button key={s.page} type="button" className="spine" data-area={area} data-last={i === before.length - 1} title={t("Back to {page}", { page: name(s) })} onClick={() => back(s)}>
            {Icon && <Icon aria-hidden="true" />}
            <bdi>{name(s)}</bdi>
          </button>
        );
      })}
    </nav>
  );
}

/** On a phone: the page before this one, at the top. Its name is left out where the bar marks it. */
export function WayBack(p: { way: Stop[]; marked: boolean; onFind: () => void }) {
  const back = useReturn(p.way);
  const name = useName();
  const last = p.way.at(-2);
  return (
    <div className="way-back" data-first={!last}>
      {last ? (
        <button type="button" data-area={last.area} aria-label={t("Back to {page}", { page: name(last) })} onClick={() => back(last)}>
          <ChevronLeft aria-hidden="true" className="flip" />
          {!p.marked && <bdi>{name(last)}</bdi>}
        </button>
      ) : (
        <span />
      )}
      <button type="button" className="way-find" aria-label={t("Find or ask")} onClick={p.onFind}>
        <Search aria-hidden="true" />
      </button>
    </div>
  );
}

export function useBackKey(way: Stop[]): void {
  const back = useReturn(way);
  const last = way.at(-2);
  useCommand(last ? { id: "way:back", name: t("Back to where you came from"), keys: "u", icon: <ChevronLeft aria-hidden="true" />, run: () => back(last) } : null);
}

/** The name of what is about to open, in its place, until the page itself says it. */
export function Coming(p: { page: string | undefined }) {
  const named = useNamed();
  const title = p.page ? named(p.page)?.name : undefined;
  // Read once: the page takes over, and must not be answered by this.
  const first = useMemo(() => title, []);
  return first ? (
    <div className="coming" aria-hidden="true">
      <p dir="auto">{first}</p>
    </div>
  ) : null;
}

const shapes = shapesOf(areas);
/** What a link calls it, without how it stands. */
function nameOf(a: Element): string {
  const name = (a.querySelector(".name") ?? a).cloneNode(true) as Element;
  for (const x of name.querySelectorAll(".status, .count, .unseen")) x.remove();
  return (name.textContent ?? "").trim().replace(/\s+/g, " ").slice(0, 200);
}
/** A link is about to be followed: what it is called, and what else is in the list that it is in. */
export function noteList(e: MouseEvent): void {
  const link = e.target instanceof Element && e.target.closest<HTMLAnchorElement>("a[href]");
  if (!link || link.origin !== location.origin) return;
  const base = `/${location.pathname.split("/")[1]}`;
  const inside = (a: HTMLAnchorElement) => `${a.pathname}${a.search}${a.hash}`.slice(base.length);
  const page = pageOf(inside(link), shapes);
  if (!isNamed(page) && page !== here()?.page && !link.closest(".tabs, .side, .bar")) called(page, nameOf(link));
  const list = link.matches("ul.rows a.row-main") ? [...document.querySelectorAll<HTMLAnchorElement>("main ul.rows a.row-main[href]")] : [];
  const rows: Beside[] = list.map((a) => ({ to: inside(a), name: nameOf(a) }));
  leaving(rows.length > 1 ? rows.slice(0, 300) : undefined);
}
