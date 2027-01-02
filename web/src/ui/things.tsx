// Kinds of object, and how to show, link and find one without knowing its area (NAV-1, NAV-9).
//
// Every object is named as events name it: `ticket:k3f9`. That name is also its permanent
// address, `/at/ticket:k3f9`, which keeps working if an area moves its pages.
import { type Query, useQueries, useQuery } from "@tanstack/react-query";
import type { LucideIcon } from "lucide-react";
import { type ComponentType, Suspense, createContext, type ReactNode, useContext, useRef } from "react";
import { Link, Navigate, useLocation, useParams } from "react-router";
import { type Refused, isShownToo, useAll } from "../api/client";
import type { Happened } from "../api/ops.gen";
import { t } from "../text";
import type { Screen } from "./screen";
import { useCameNear } from "./seen";
import { Notice, Waiting } from "./states";

/** What is known about an object at a glance. */
export type Glance = { title: string; status?: ReactNode };
export type Found = Glance & { subject: string };

export type Kind = {
  /** As in the object's name: `ticket`. */
  kind: string;
  name: string;
  icon: LucideIcon;
  /** Where its page is: `/tickets/t/k3f9`. */
  to: (id: string) => string;
  /** Uses `call`. Kept current like any other read. */
  look: (id: string) => Promise<Glance>;
  /** Objects whose title or identifier fits, best first. For the command menu. */
  find?: (text: string) => Promise<Found[]>;
  /** What happened to one, in a sentence that calls it "it": "Builder claimed it". `undefined` if another change made at the same time says it. */
  happened?: (what: Happened) => ReactNode | undefined;
  /** How people write it in text, with the identifier as the first group: `/#([0-9a-z]{5,12})\b/`. */
  written?: RegExp;
  /** What is shown of it where someone shares it, below its link, if that says more. */
  preview?: ComponentType<{ id: string }>;
  /** What someone who has to act on it reads first. Now shows it below what they can do. */
  brief?: ComponentType<{ id: string }>;
};

/** One line in an object's history of links: "Fixed by", and the pull request. */
export type Connection = { how: string; subject: string };

/** Something to begin: the page it is on, and the command there that begins it, if going there is not all. */
export type Start = { name: string; also: string; to: string; command?: string; keys?: string; /** Who may: whoever writes in some team, or whoever manages the organization. Everyone, if it says nothing. */ needs?: "write" | "manage"; /** A sentence can begin it: what the command menu says then. */ named?: (text: string) => string | undefined; /** Has the command too, so that it can be begun without leaving the page someone is on. */ here?: ComponentType };
export type Area = {
  path: string;
  name: string;
  icon: LucideIcon;
  /** The second key of `g` and then this, which goes there. */
  key: string;
  page: Screen;
  /** Other words that people look for it by, such as what other tools call it. */
  also?: string;
  /** What people begin here. The command menu offers it from every page. */
  starts?: Start[];
  /** Its pages that are found by their own name, also from elsewhere. */
  pages?: { name: string; also?: string; to: string }[];
  /** Shown beside its name in the menu, such as how much waits there. */
  badge?: ComponentType;
  /** Pages under this address are for anyone, without signing in. */
  outside?: { path: string; page: ComponentType };
  kinds?: Kind[];
  /** What this area knows is connected to any object, including those of other areas. */
  connected?: (subject: string) => Promise<Connection[]>;
  /** What shows that an object does what it should, if anything does (EV-24). */
  evidence?: ComponentType<{ subject: string }>;
  /** The conversation about an object. Chat gives this for all of them (CHAT-6). */
  discussion?: ComponentType<{ subject: string }>;
  /** The open questions about an object, which chat gives too. */
  asked?: ComponentType<{ subject: string }>;
  /** The kinds that have a conversation. A page of any other kind shows none. */
  discusses?: string[];
  /** What this area lets a team decide about how it works. `team` is its identifier. */
  team?: ComponentType<{ team: string; members: string[]; manage: boolean }>;
  /**
   * What shows that a pull request does what it should (EV-1). The pull request gives what it was
   * for, what people said about it, and the rest folded, and this puts them in order.
   */
  change?: ComponentType<{ subject: string; intent: ReactNode; people: ReactNode; rest: ReactNode; /** What to say first if it claims nothing. */ without?: string; /** Who is to show what is missing. */ author?: string; /** What can be said about a claim that nothing shows, by the ticket and criterion it is from. */ open?: ReadonlyMap<string, ReactNode>; /** What can be said about all of those at once. */ openAll?: ReactNode; /** How many checks ended. */ ended?: number }>;
};

/** The evidence of an object, on its own page. */
export function EvidenceOf(p: { subject: string }) {
  const Shown = useAreas().find((a) => a.evidence)?.evidence;
  return (
    <Suspense fallback={null}>
      {Shown && <Shown subject={p.subject} />}
    </Suspense>
  );
}

/** Every area, given by the shell. Shared parts read it from here, since areas themselves use shared parts. */
export const Areas = createContext<Area[]>([]);
export const useAreas = (): Area[] => useContext(Areas);
export const useKinds = (): Kind[] => useAreas().flatMap((a) => a.kinds ?? []);

export function useKind(subject: string): { kind: Kind | undefined; id: string } {
  const at = subject.indexOf(":");
  const kinds = useKinds();
  return { kind: kinds.find((k) => k.kind === subject.slice(0, at)), id: subject.slice(at + 1) };
}

/** The object whose own page is on screen, if there is one: `ticket:k3f9`. */
export function useViewed(): string | undefined {
  const { pathname } = useLocation();
  const kinds = useKinds();
  const id = pathname.split("/").pop();
  const kind = id ? kinds.find((k) => k.to(id) === pathname) : undefined;
  return kind && `${kind.kind}:${id}`;
}

export function useGlance(subject: string, wanted = true) {
  const { kind, id } = useKind(subject);
  return useQuery<Glance, Refused>({
    queryKey: ["glance", subject],
    queryFn: () => (kind ? kind.look(id) : Promise.reject(new Error(subject))),
    enabled: kind !== undefined && wanted,
    retry: false,
    staleTime: (q) => (isShownToo(q as unknown as Query) ? Number.POSITIVE_INFINITY : 5000),
  });
}

/** A title as it reads in a sentence: without the `fix(till):` that programmers put before it, and without marks. */
const bare = (title: string): string =>
  title
    .replace(/^[a-z]+(\([^)]*\))?!?: /i, "")
    .replaceAll(/[\s\\`*_[\]<>|]+/g, " ")
    .trim()
    .toLowerCase();

/** A link to an object by its name, with its title and state. Says so if the reader cannot see it. Until that is known, it is marked as loading. */
export function Reference(p: { subject: string; part?: string; plain?: boolean; /** What stands before it. A title that says the same is not said twice. */ said?: string; /** Its title, if whoever shows it has read it already. With `plain`, nothing is read then. */ title?: string | null | undefined; /** In long lists: it is read once it comes near the screen, and shows its identifier before. */ whenNear?: boolean }) {
  const { kind, id } = useKind(p.subject);
  const place = useRef<HTMLAnchorElement>(null);
  const near = useCameNear(place, p.whenNear === true);
  const wanted = near && !(p.plain && p.title);
  const read = useGlance(p.subject, wanted);
  const data = read.data ?? (p.title ? { title: p.title } : undefined);
  const isPending = wanted && !data;
  const { isError } = read;
  if (!kind) return <span className="mono">{p.subject}</span>;
  if (isError)
    return (
      <span className="reference" title={t("It does not exist, or you do not have access to it.")}>
        <kind.icon aria-hidden="true" />
        <span className="muted">
          {kind.name} <span className="mono">{id}</span>
        </span>
      </span>
    );
  return (
    <Link ref={place} className="reference" to={kind.to(id) + (p.part ? `#${p.part}` : "")} data-state={isPending ? "loading" : near || data ? undefined : "later"}>
      <kind.icon aria-label={kind.name} />
      {data && p.said && bare(p.said).includes(bare(data.title)) ? (
        <>
          <span className="mono">{id}</span>
          <span className="unseen" dir="auto">
            {data.title}
          </span>
        </>
      ) : (
        <span dir="auto">{data?.title ?? id}</span>
      )}
      {!p.plain && data?.status}
    </Link>
  );
}

/** Links to several objects, one on each line. Those of one kind that read the same, such as a question that many ask, are one line that says how many. */
export function References(p: { subjects: string[] }) {
  const kinds = useKinds();
  const glances = useQueries({
    queries: p.subjects.map((subject) => {
      const [kind = "", id = ""] = subject.split(":");
      const known = kinds.find((k) => k.kind === kind);
      return {
        queryKey: ["glance", subject],
        queryFn: () => (known ? known.look(id) : Promise.reject(new Error(subject))),
        enabled: known !== undefined,
        retry: false,
        staleTime: 5000,
      };
    }),
  });
  const lines = new Map<string, string[]>();
  for (const [i, subject] of p.subjects.entries()) {
    const title = glances[i]?.data?.title;
    const key = title === undefined ? subject : `${subject.split(":")[0]} ${title}`;
    lines.set(key, [...(lines.get(key) ?? []), subject]);
  }
  return (
    <ul className="plain">
      {[...lines.values()].map((same) => (
        <li key={same[0]}>
          <Reference subject={same[0] ?? ""} /> {same.length > 1 && <span className="muted">{t("{n} like this", { n: same.length })}</span>}
        </li>
      ))}
    </ul>
  );
}

/** What a run is about, by its name. What has neither a page nor a name people know is left out. */
export function About(p: { subject: string; plain?: boolean; whenNear?: boolean }) {
  const { kind, id } = useKind(p.subject);
  if (kind) return <Reference {...p} />;
  const branch = p.subject.startsWith("ref:") && id.split(/\/refs\/(?:heads|tags)\//)[1];
  return branch ? <bdi className="mono small">{branch}</bdi> : null;
}

/** The name of a place or an object. Its address stays where it has none, or where the reader cannot see it. */
function NameOf(p: { of: string }) {
  const team = useAll("access.teams", {}, p.of.startsWith("team:")).data?.items.find((x) => x.scope === p.of);
  const glance = useGlance(p.of).data;
  return <bdi>{team?.name ?? glance?.title ?? p.of}</bdi>;
}
/** A sentence of the server that says places by their address, such as `team:core`, with their names instead. */
export function WithNames(p: { text: string }) {
  return p.text.split(/(\bteam:\w+(?:-\w+)*|\b[a-z]+:\w+)/).map((part, i) => (i % 2 === 0 ? part : <NameOf key={part} of={part} />));
}

/** What someone who has to act on an object reads first. Nothing for the kinds that have no such thing. */
export function InShort(p: { subject: string }) {
  const { kind, id } = useKind(p.subject);
  if (!kind?.brief) return null;
  return (
    <Suspense fallback={null}>
      <kind.brief id={id} />
    </Suspense>
  );
}

/** What there is to see of an object that someone shared, such as a recording to play (EV-24). */
export function Preview(p: { subject: string }) {
  const { kind, id } = useKind(p.subject);
  if (!kind?.preview) return null;
  return (
    <Suspense fallback={null}>
      <kind.preview id={id} />
    </Suspense>
  );
}

/** As much of a commit's identifier as people tell each other. */
export const short = (commit: string): string => commit.slice(0, 9);

/** A commit by its short identifier, for beside its title or in a sentence. It leads to its page. */
export function Commit(p: { repo: string; id: string }) {
  const { kind, id } = useKind(`commit:${p.repo}/${p.id}`);
  if (!kind) return <span className="mono">{short(p.id)}</span>;
  return (
    <Link className="mono" to={kind.to(id)}>
      {short(p.id)}
    </Link>
  );
}

/** The page of a permanent address. */
export function At() {
  const { "*": rest = "" } = useParams();
  const { search, hash } = useLocation();
  const { kind, id } = useKind(rest);
  // The page it goes to may have to be fetched, and until then this one is what is seen.
  if (kind)
    return (
      <>
        <Waiting />
        <Navigate to={kind.to(id) + search + hash} replace />
      </>
    );
  return <Notice title={t("Not here")} alone>{t("This address does not name anything Plumbline knows. Check that it was copied whole.")}</Notice>;
}

/** The permanent address of an object, or of a part of it such as a comment. */
export const addressOf = (org: string, subject: string, part?: string): string =>
  `${location.origin}/${org}/at/${subject}${part ? `#${part}` : ""}`;
