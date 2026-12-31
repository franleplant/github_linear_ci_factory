// The only file that talks to the server, so everything the screen can do is an operation, and
// every operation is also an MCP tool (G15). `scripts/check.sh` fails if another file calls fetch.
import { type Query, type QueryClient, type QueryKey, type UseQueryResult, hashKey, keepPreviousData, useMutation, useQueries, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";
import { fromServer, t } from "../text";
import { forgetKept } from "../ui/kept";
import { whileNeeded } from "./aside";
import { asMcp as mcp } from "./command";
import { type OpName, type Ops, ops } from "./ops.gen";

export type Refusal = { code: string; message: string; try_again?: string; detail?: unknown };

export class Refused extends Error {
  readonly refusal: Refusal;
  constructor(refusal: Refusal) {
    super(refusal.message);
    this.refusal = refusal;
  }
}

const offline = (): Refusal => ({ code: "offline", message: t("Plumbline cannot be reached. Check your connection. It is tried again by itself.") });
/** What someone did is not tried forever, because by then they may have thought of something else. */
const notDone = (): Refusal => ({ code: "offline", message: t("Plumbline cannot be reached, so this may not be done yet. Check your connection, and try again.") });

const translated = (r: Refusal): Refusal => ({ ...r, message: plainly(r.message) });

/**
 * Asks again by itself where the server says that this was too much at once. Nothing was done then, so
 * that is safe for actions as well. After about half a minute, whoever asked hears about it.
 */
async function patiently(path: string, init: RequestInit): Promise<Response> {
  for (let tries = 1; ; tries++) {
    const response = await fetch(path, init);
    if (response.status !== 429 || tries > 10) return response;
    const seconds = Number(response.headers.get("retry-after")) || 1;
    if (seconds > 10) return response;
    // Longer each time, because everything else that was refused comes back too.
    await new Promise((go) => setTimeout(go, Math.max(seconds, Math.min(tries, 3)) * 1000));
  }
}

async function send(path: string, body: unknown, headers: Record<string, string> = {}): Promise<unknown> {
  let response: Response;
  let text: string;
  try {
    const init = { method: "POST", headers: { "content-type": "application/json", ...headers }, body: JSON.stringify(body) };
    response = await patiently(path, init);
    // The connection can also end halfway through the answer.
    text = await response.text();
  } catch {
    throw new Refused(offline());
  }
  let answer: unknown;
  try {
    answer = JSON.parse(text);
  } catch {
    answer = { code: "broken", message: text || response.statusText };
  }
  if (!response.ok) throw new Refused(translated(answer as Refusal));
  return answer;
}

/** Keeps a file as your own, to then use by its `id`. */
export async function upload(file: File): Promise<Ops["files.put"]["output"]> {
  let response: Response;
  try {
    response = await patiently(`/files/${org()}?name=${encodeURIComponent(file.name)}`, { method: "POST", body: file });
  } catch {
    throw new Refused(offline());
  }
  const answer: unknown = await response.json();
  if (!response.ok) throw new Refused(translated(answer as Refusal));
  return answer as Ops["files.put"]["output"];
}
/** Where an image, a video or a download comes from. */
/** What was not pushed from a workbench, as a Git bundle. */
export const unpushedUrl = (id: string): string => `/unpushed/${org()}/${id}`;
export const fileUrl = (id: string): string => `/files/${org()}/${id}`;
/** Where the archive of an export comes from. */
export const exportUrl = (id: string): string => `/exports/${org()}/${id}`;
/** Where a running copy of a change is shown. It has an address of its own, to which this leads. */
export const previewUrl = (id: string): string => `/enter/${org()}/${id}`;
/** A connection to a terminal: bytes both ways, and its size as text. */
export function openTerminal(id: string): WebSocket {
  const socket = new WebSocket(`${location.origin.replace(/^http/, "ws")}/terminal/${org()}/${id}`);
  socket.binaryType = "arraybuffer";
  return socket;
}
/** The contents of a kept file, or nothing if it is gone or may not be read. */
export async function fileBytes(id: string): Promise<ArrayBuffer | null> {
  const r = await fetch(fileUrl(id));
  return r.ok ? r.arrayBuffer() : null;
}

/** Where the bytes of a file in a repository come from. */
export const rawUrl = (repo: string, at: string, path: string): string =>
  `/raw/${org()}/${encodeURIComponent(repo)}/${path.split("/").map(encodeURIComponent).join("/")}?at=${encodeURIComponent(at)}`;
/** What `git clone` takes. */
export const cloneUrl = (repo: string): string => `${location.origin}/git/${org()}/${encodeURIComponent(repo)}.git`;

/** How to make a change. */
export type Asking = {
  /** Repeating it with the same key has no further effect. */
  key?: string;
  /** Refuse if this object, such as `ticket:k3f9`, changed since this version. */
  expect?: { subject: string; version: number };
  /** The suggestion of a model that this agrees to, so that the record says so (NAV-12). */
  suggestion?: string;
};
export type Happening = { kind: string; subject: string };

/** Asks who is there to show that it is them. Says whether they did. */
type Confirming = () => Promise<boolean>;
let confirmed: Confirming = () => Promise.resolve(false);
export function whenPersonNeeded(confirm: Confirming): void {
  confirmed = confirm;
}

/**
 * `seq` is the position of the log at which it was read or done. `current` is there if the server
 * will send the answer again whenever it is another one, and says which version this is. `sends` is
 * there if it sends this page what the action changed.
 */
type Reply = { output: unknown; events: Happening[]; seq: number; current?: number | null; sends?: boolean };

async function ask(op: OpName, input: unknown, asking: Asking & { preview?: boolean }, headers: Record<string, string> = {}): Promise<Reply> {
  if (asking.key) headers["idempotency-key"] = asking.key;
  if (asking.expect) headers["expect-version"] = `${asking.expect.subject}@${asking.expect.version}`;
  if (asking.suggestion) headers.suggestion = asking.suggestion;
  if (asking.preview) headers.preview = "true";
  // What is about one's own account is in no organization.
  const path = `/api/v1/${org() || "-"}/${op}`;
  try {
    return (await send(path, input, headers)) as Reply;
  } catch (e) {
    if (e instanceof Refused && e.refusal.code === "offline" && !ops[op].query) throw new Refused(notDone());
    if (!(e instanceof Refused && e.refusal.code === "needs_person" && (await confirmed()))) throw e;
    return (await send(path, input, headers)) as Reply;
  }
}

/** Does an action, or reads something. What is read for something on screen is kept current with it. */
export async function call<O extends OpName>(op: O, input: Ops[O]["input"], asking: Asking = {}): Promise<Ops[O]["output"]> {
  const client = page !== undefined && ops[op].query && !ofAccount(op) ? following : undefined;
  const kept = client && note(client, ["call", op, input]);
  return (await (kept ? follow(client, ["call", op, input], op, input) : ask(op, input, asking))).output as Ops[O]["output"];
}

/** What passes by itself. Whoever asked for too much at once only waits a moment, and is not shown a failure. */
const again = (e: unknown) => e instanceof Refused && ["offline", "unavailable", "too_many"].includes(e.refusal.code);

/** First parts of addresses that are about a person, and in no organization. */
const PERSONAL = ["account", "join"];
/** The organization on screen. It is the first part of every address, so a link says where it leads. */
export const org = (): string => {
  if (onHelp()) return lastOrg() || "public";
  const first = decodeURIComponent(location.pathname.split("/")[1] ?? "");
  return PERSONAL.includes(first) ? "" : first;
};
/** The documentation is not in an organization, and can be read without signing in to one. */
export const onHelp = (): boolean => /^\/help(\/|$)/.test(location.pathname);
/** The one used last in this browser, for an address that names none. */
export const lastOrg = (): string => localStorage.getItem("org") ?? "";
export const rememberOrg = (): void => localStorage.setItem("org", org());

/** What is about one's own account has a log of its own, and its positions say nothing about the organization's. */
const ofAccount = (op: unknown): boolean => String(op).startsWith("account.");
/** The position of the log at which each read was last made. */
const readAt = new Map<string, number>();

/** The name of the connection on which this page follows what happens. Nothing while there is none. */
let page: string | undefined;
/** Counts connections, because the browser makes a new one of the same name after a break. */
let connection = 0;
/** Everything this page has read, by its number. */
const numbered: QueryKey[] = [];
const numbers = new Map<string, number>();
/** The version of each answer that the server keeps current. The others are read again whenever something happens. */
const current = new Map<string, number>();
/** The version of the newest answer that the server sent by itself on this connection. */
const sentAt = new Map<string, number>();
/** Those being asked, and whether something that was asked later left them out. */
const onTheWay = new Set<{ hash: string; left: boolean }>();
/** Counts what is asked, because the server can hear it in another order. */
let turn = 0;

function numberOf(key: QueryKey): number {
  const hash = hashKey(key);
  const known = numbers.get(hash);
  if (known !== undefined) return known;
  numbers.set(hash, numbered.push(key) - 1);
  return numbered.length - 1;
}

/** Those on screen, while it follows what happens. */
let following: QueryClient | undefined;
/**
 * What a query asked with `call`, for those that put several answers together. `round` says in which
 * of its fetches. It is current while the server keeps all of that current.
 */
const asked = new WeakMap<Query, { round: number; hashes: Set<string> }>();
const roundOf = (q: Query): number => q.state.dataUpdateCount + q.state.errorUpdateCount;
const isRead = (q: Query): boolean => q.meta?.read === true;
/** It asks again by itself, because nothing that happens in the organization changes it. */
const isApart = (q: Query): boolean => q.meta?.apart === true;

/**
 * Notes who may be asking this. A function cannot know which query called it, so it counts for each
 * that is being fetched. At worst, one of them is then asked again without need. False if there is none.
 */
function note(client: QueryClient, key: QueryKey): boolean {
  const asking = client.getQueryCache().findAll({ type: "active", fetchStatus: "fetching", predicate: (q) => !isRead(q) && !isApart(q) });
  for (const q of asking) {
    const known = asked.get(q);
    if (known?.round === roundOf(q)) known.hashes.add(hashKey(key));
    else asked.set(q, { round: roundOf(q), hashes: new Set([hashKey(key)]) });
  }
  return asking.length > 0;
}
/** Whether the server says it when this is another one, so that there is no need to ask. */
function isCurrent(q: Query): boolean {
  if (isRead(q)) return current.has(q.queryHash);
  const last = asked.get(q);
  return last !== undefined && last.round === roundOf(q) - 1 && [...last.hashes].every((h) => current.has(h));
}

/**
 * Whether another part of the page shows it already. While this page follows what happens, it is read
 * again for that one, so the same name in a hundred rows is not asked for a hundred times.
 */
export const isShownToo = (q: Query): boolean => page !== undefined && q.state.data !== undefined && !q.state.isInvalidated && q.getObserversCount() > 1;

/** Asks, and has the server keep the answer current. */
async function follow(client: QueryClient, key: QueryKey, op: OpName, input: unknown): Promise<Reply> {
  const [hash, to, on] = [hashKey(key), page, connection];
  const number = numberOf(key);
  const active = client.getQueryCache().findAll({ type: "active" });
  const shows = new Set(active.flatMap((q) => (isRead(q) ? [q.queryHash] : [...(asked.get(q)?.hashes ?? [])])).flatMap((h) => numbers.get(h) ?? []));
  // The server forgets everything else when it hears this.
  for (const h of [...current.keys()]) if (!shows.has(numbers.get(h) ?? -1)) current.delete(h);
  // Also what is still on its way, for example while one part of the page takes the place of another.
  for (const w of onTheWay) w.left ||= w.hash === hash || !shows.has(numbers.get(w.hash) ?? -1);
  const mine = { hash, left: false };
  onTheWay.add(mine);
  const about = () => ({ page: to ?? "", question: String(number), shows: [...shows].join(","), turn: String(turn++) });
  const reply = await ask(op, input, {}, to ? about() : {}).finally(() => onTheWay.delete(mine));
  if (mine.left) return reply;
  // Without the last, something newer was sent while this was on its way.
  const newest = reply.current != null && reply.current >= (sentAt.get(hash) ?? 0);
  if (on === connection && newest && reply.current != null) current.set(hash, reply.current);
  else if (on !== connection || reply.current == null || key[0] === "call") current.delete(hash);
  return reply;
}

/** Reads something, and asks the server to keep it current. */
async function read(client: QueryClient, key: QueryKey): Promise<unknown> {
  const [op, input] = key as [OpName, unknown];
  const reply = await follow(client, key, op, input);
  const hash = hashKey(key);
  if (reply.current != null && reply.current < (current.get(hash) ?? 0)) return client.getQueryData(key) ?? reply.output;
  // One's own account is in another log, whose positions say nothing about this one.
  if (!ofAccount(op)) readAt.set(hash, reply.seq);
  return reply.output;
}

/** The server sends an answer that is another one now, or only says that it has to be asked for. */
function sent(client: QueryClient, data: string): void {
  const news = JSON.parse(data) as { number: number; seq?: number; current?: number; output?: unknown };
  const key = numbered[news.number];
  if (!key) return;
  const hash = hashKey(key);
  if (news.current !== undefined) sentAt.set(hash, Math.max(news.current, sentAt.get(hash) ?? 0));
  if (key[0] === "call") {
    // Whoever asked this puts it together with other answers, so it has to ask again.
    current.delete(hash);
    void client.invalidateQueries({ predicate: (q) => asked.get(q)?.hashes.has(hash) ?? false });
  } else if (news.current === undefined) {
    current.delete(hash);
    void client.invalidateQueries({ queryKey: key, exact: true });
  } else if (news.current >= (current.get(hash) ?? 0)) {
    current.set(hash, news.current);
    if (news.seq !== undefined) readAt.set(hash, news.seq);
    client.setQueryData(key, news.output);
  }
}

/** The server says up to where in the log these answers are known to be what a fresh read would give. */
function upTo(data: string): void {
  const news = JSON.parse(data) as { seq: number; numbers: number[] };
  for (const n of news.numbers) {
    const hash = numbered[n] && hashKey(numbered[n]);
    if (hash && current.has(hash)) readAt.set(hash, Math.max(news.seq, readAt.get(hash) ?? 0));
  }
}

/** All inputs together are too many for the type of a pair with one of them, so here they are only something. */
const keyOf = (op: OpName, input: unknown): QueryKey => [op, input];
const reading = <O extends OpName>(op: O, input: Ops[O]["input"], enabled: boolean) => ({
  queryKey: keyOf(op, input),
  queryFn: async ({ client, queryKey }: { client: QueryClient; queryKey: QueryKey }) => (await read(client, queryKey)) as Ops[O]["output"],
  retry: (_: number, e: Error) => again(e),
  retryDelay: (n: number) => Math.min(500 * 2 ** n, 5000),
  networkMode: "always" as const,
  // Another part of the page that shows it too has no need to ask, while the server says when it is
  // another one. Coming back to the page still asks, because the connection may have gone silent.
  staleTime: (q: unknown) => (isCurrent(q as Query) || isShownToo(q as Query) ? Number.POSITIVE_INFINITY : 0),
  refetchOnWindowFocus: "always" as const,
  refetchOnReconnect: "always" as const,
  meta: { read: true },
  enabled,
});

/**
 * What a view shows. It stays current by itself while `useLive` is mounted. Progress is not told
 * as something that happened, so for that say with `going` while it should be asked for again.
 *
 * For a list this is its first page. Show `More` for the others, or read all of it with `useAll`.
 */
export function useRead<O extends OpName>(op: O, input: Ops[O]["input"], enabled = true, going?: (now: Ops[O]["output"]) => boolean) {
  return useQuery<Ops[O]["output"], Refused>({
    ...reading(op, input, enabled),
    refetchInterval: (q) => (going && q.state.data !== undefined && going(q.state.data) ? 1000 : false),
  });
}

type Page = { items: unknown[]; next?: string | null };
/** The operations that give a list in pages. */
export type Paged = { [O in OpName]: Ops[O] extends { input: { after?: string | null }; output: Page } ? O : never }[OpName];

/** Puts the pages together. While there is nothing to show yet and more to come, it is still loading. */
function joined<T extends Page>(pages: UseQueryResult<T, Refused>[]): UseQueryResult<T, Refused> {
  const [first] = pages;
  // Kept as it is, so that whoever shows it can tell that it is the same.
  if (first && pages.length === 1) return first;
  const items = pages.flatMap((p) => p.data?.items ?? []);
  const failed = pages.find((p) => p.error && !p.data);
  const last = pages.at(-1);
  if (!first?.data) return first as UseQueryResult<T, Refused>;
  if (failed) return failed;
  if (items.length === 0 && last?.isPending) return last;
  // The type allows no `next` that is left out, but every reader of a page has to expect one.
  return { ...first, data: { ...first.data, items, next: null } } as UseQueryResult<T, Refused>;
}
/**
 * A whole list, for choosing from it, for finding a name in it, or where it stays short. Each page
 * is kept current like any other read. Not for lists that grow with every day of work.
 */
export function useAll<O extends Paged>(op: O, input: Ops[O]["input"], enabled = true): UseQueryResult<Ops[O]["output"], Refused> {
  const client = useQueryClient();
  const inputs = [input];
  // The next page is known once the one before it is there, and that shows this again.
  for (let at = input; ; ) {
    const { next } = client.getQueryData<Page>([op, at]) ?? {};
    if (!next || inputs.length === MOST_PAGES) break;
    at = { ...input, after: next };
    inputs.push(at);
  }
  // What goes wrong is always a `Refused`, but queries in a list have no way to say so.
  const combine = joined as (pages: UseQueryResult[]) => UseQueryResult;
  return useQueries({ queries: inputs.map((i) => reading(op, i, enabled)), combine }) as UseQueryResult<Ops[O]["output"], Refused>;
}
/** What is there of the answers to several inputs, for more than can be asked about at a time. While one changes, its last answer stays. */
export function useEach<O extends OpName>(op: O, inputs: Ops[O]["input"][]): Ops[O]["output"][] {
  const there = (all: UseQueryResult[]) => all.flatMap((r) => (r.data === undefined ? [] : [r.data as Ops[O]["output"]]));
  return useQueries({ queries: inputs.map((i) => ({ ...reading(op, i, true), placeholderData: keepPreviousData })), combine: there }) as Ops[O]["output"][];
}
/** What there is of a list that is read further back on demand. */
export type Back<T> = {
  /** The newest page, to show while there is none, or one that could not be read. */
  first: UseQueryResult<T, Refused>;
  /** All that was read, newest first, without a gap. */
  pages: T[];
  busy: boolean;
  /** Absent once there is no more. */
  more: (() => void) | undefined;
};
/**
 * A list that has no end worth reading at once, page by page. `then` says what to ask after an answer,
 * if there is more. When something new comes, every page begins somewhere else and is read again. What
 * was there stays on screen until all of them are.
 */
export function useBack<O extends OpName>(op: O, input: Ops[O]["input"], then: (page: Ops[O]["output"]) => Ops[O]["input"] | undefined): Back<Ops[O]["output"]> {
  const client = useQueryClient();
  const of = hashKey(keyOf(op, input));
  const [asked, setAsked] = useState({ of, many: 1 });
  const many = asked.of === of ? asked.many : 1;
  const inputs = [input];
  for (let at: Ops[O]["input"] | undefined = input; inputs.length < many; inputs.push(at)) {
    const page: Ops[O]["output"] | undefined = client.getQueryData(keyOf(op, at));
    at = page && then(page);
    if (!at) break;
  }
  const all = useQueries({ queries: inputs.map((i) => reading(op, i, true)) }) as UseQueryResult<Ops[O]["output"], Refused>[];
  const there = all.flatMap((r) => (r.data === undefined ? [] : [r.data]));
  const kept = useRef({ of, pages: there });
  if (there.length === all.length || kept.current.of !== of) kept.current = { of, pages: there };
  const { pages } = kept.current;
  const last = pages.at(-1);
  return {
    first: (all.find((r) => r.error && r.data === undefined) ?? all[0]) as UseQueryResult<Ops[O]["output"], Refused>,
    pages,
    busy: there.length < all.length,
    more: last && then(last) ? () => setAsked({ of, many: inputs.length + 1 }) : undefined,
  };
}
/** Only so that a mistake in the server cannot make a page ask forever. */
const MOST_PAGES = 1000;

/** The same where nothing is shown that has to stay current, such as in the command menu. */
export async function callAll<O extends Paged>(op: O, input: Ops[O]["input"]): Promise<Ops[O]["output"]["items"][number][]> {
  const items: unknown[] = [];
  let at = input;
  for (let pages = 0; pages < MOST_PAGES; pages++) {
    const page: Page = await call(op, at);
    items.push(...page.items);
    if (!page.next) break;
    at = { ...input, after: page.next };
  }
  return items as Ops[O]["output"]["items"][number][];
}

/** What is on screen of the organization at one moment, to see later whether any of it became another one. */
export type Shown = Map<string, unknown>;
/** Whether all of it is still on screen and unchanged. More may have come. */
export const unchanged = (before: Shown, now: Shown): boolean => [...before].every(([hash, data]) => now.has(hash) && now.get(hash) === data);

/** How far what is on screen is current for certain, and a way to read all of it again. */
export function useCurrent(op: OpName): { at: () => number | undefined; refresh: () => Promise<void>; shown: () => Shown } {
  const client = useQueryClient();
  return {
    // An answer that is another one in no way stays the same thing in memory, however often it is read.
    // How the server itself is doing is another one each time, and nobody changed that.
    shown: () => new Map(client.getQueryCache().findAll({ type: "active", predicate: (q) => !isApart(q) }).map((q) => [q.queryHash, q.state.data])),
    at: () => {
      const reads = client.getQueryCache().findAll({ type: "active", predicate: (q) => q.state.status === "success" && ofAccount(q.queryKey[0]) === ofAccount(op) });
      const known = reads.flatMap((q) => readAt.get(q.queryHash) ?? []);
      return known.length ? Math.min(...known) : undefined;
    },
    refresh: () => readAgain(client),
  };
}

/**
 * Reads again what is on screen. A first read that is still under way is not started anew by that,
 * and its answer may be from before the change, so it is asked once more when it is there.
 */
async function readAgain(client: QueryClient, some: (q: Query) => boolean = () => true): Promise<void> {
  const which = (q: Query) => !isApart(q) && some(q);
  const first = client.getQueryCache().findAll({ type: "active", fetchStatus: "fetching", predicate: (q) => q.state.data === undefined });
  await client.invalidateQueries({ predicate: which });
  await Promise.all(first.filter(which).map((q) => client.invalidateQueries({ queryKey: q.queryKey, exact: true })));
}

/**
 * How long to wait for the server to say on the connection this page follows that it heard of an
 * action. Without that, the connection is silent, although nobody said that it ended.
 */
const SILENT = 2000;
/** The newest of one's own actions the server said it heard of, on this connection. */
let heard = 0;
let reconnect: () => void = () => undefined;

/** After an action, brings what is on screen up to date. */
function catchUp(client: QueryClient, op: OpName, reply: Reply | undefined, on: number): void {
  // Everyone's names are long and change seldom, and the server says when they do.
  const names = (q: Query) => op.startsWith("access.") || q.queryKey[0] !== "access.members" || !isCurrent(q);
  // What it does not send on this connection has to be asked for.
  if (!reply?.sends || on !== connection) return void readAgain(client, names);
  void readAgain(client, (q) => !isCurrent(q));
  setTimeout(() => {
    if (on !== connection || heard >= reply.seq) return;
    void readAgain(client);
    reconnect();
  }, SILENT);
}

/** Carries out any action. A lost reply is retried with the same key, so it never happens twice. */
export function useStart(): <O extends OpName>(op: O, input: Ops[O]["input"], asking?: Asking) => Promise<Ops[O]["output"]> {
  const client = useQueryClient();
  return async (op, input, asking = {}) => {
    const key = asking.key ?? crypto.randomUUID();
    const on = connection;
    let reply: Reply | undefined;
    try {
      for (let n = 0; ; n++) {
        try {
          reply = await ask(op, input, { ...asking, key }, page !== undefined && !ofAccount(op) ? { page } : {});
          return reply.output as Ops[typeof op]["output"];
        } catch (e) {
          if (!again(e) || n === 4) throw e;
          await new Promise((r) => setTimeout(r, 200 * 2 ** n));
        }
      }
    } finally {
      catchUp(client, op, reply, on);
    }
  };
}

/** What an action does to an answer that is on screen, to show it before the server has answered. */
export type Now<O extends OpName> = { read: OpName; show: (now: unknown, input: Ops[O]["input"]) => unknown };
export const nowIn = <O extends OpName, R extends OpName>(read: R, show: (now: Ops[R]["output"], input: Ops[O]["input"]) => Ops[R]["output"]): Now<O> => ({ read, show: show as Now<O>["show"] });

/** Shows what an action does at once, and takes it back if it is refused. */
function showing<O extends OpName>(client: QueryClient, { read, show }: Now<O>) {
  return {
    // One after the other, or the second could arrive before the first that it builds on.
    scope: { id: read },
    onMutate: async (input: Ops[O]["input"]) => {
      // An answer that is on its way does not know of this yet.
      await client.cancelQueries({ queryKey: [read] });
      const before = client.getQueriesData({ queryKey: [read] });
      client.setQueriesData({ queryKey: [read] }, (now: unknown) => now && show(now, input));
      return before;
    },
    onError: (_error: Refused, _input: Ops[O]["input"], before?: [QueryKey, unknown][]) => {
      for (const [key, was] of before ?? []) client.setQueryData(key, was);
    },
    // Also when it went well. What it did may leave the answer as the server knows it, and then the
    // server sends nothing that would correct what was shown here.
    onSettled: () => void client.invalidateQueries({ queryKey: [read] }),
  };
}

/**
 * One action, and how it is going. What is to follow from it does so also when its button is gone by
 * then, because what it changed can be on screen before the answer is here.
 */
export function useAct<O extends OpName>(op: O, asking: () => Asking = () => ({}), now?: Now<O>) {
  type Output = Ops[O]["output"];
  type Input = Ops[O]["input"];
  const start = useStart();
  const client = useQueryClient();
  const act = useMutation<Output, Refused, Input, [QueryKey, unknown][]>({ mutationFn: (input) => start(op, input, asking()), networkMode: "always", ...(now ? showing(client, now) : {}) });
  const mutate = (input: Input, then: { onSuccess?: (output: Output) => void; onError?: (e: Refused) => void; onSettled?: () => void } = {}): void =>
    void act
      .mutateAsync(input)
      .then(then.onSuccess, then.onError ?? (() => undefined))
      .finally(then.onSettled);
  return { ...act, mutate };
}

/**
 * One action whose result is shown at once in what `read` gave, before the server has answered. If
 * it is refused, what was there comes back, and the reason is in `error` (PLAN-3).
 */
export function useActNow<O extends OpName, R extends OpName>(op: O, read: R, show: (now: Ops[R]["output"], input: Ops[O]["input"]) => Ops[R]["output"]) {
  const start = useStart();
  const client = useQueryClient();
  return useMutation<Ops[O]["output"], Refused, Ops[O]["input"], [QueryKey, unknown][]>({ mutationFn: (input) => start(op, input), networkMode: "always", ...showing(client, nowIn<O, R>(read, show)) });
}

/** SHA-256 in hexadecimal, for a secret that the server must not see. */
export async function hashOf(secret: string): Promise<string> {
  const bytes = new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(secret)));
  return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
}

/** What an action would do, without doing it (MCP-10). */
export function usePreview<O extends OpName>(op: O, input: Ops[O]["input"], enabled: boolean) {
  return useQuery<Happening[], Refused>({
    queryKey: ["preview", op, input] as QueryKey,
    queryFn: async () => (await ask(op, input, { preview: true })).events,
    retry: false,
    networkMode: "always",
    enabled,
  });
}

/** The answer an action would give, without doing it. For actions whose answer says what they change. */
export function useWouldAnswer<O extends OpName>(op: O, input: Ops[O]["input"], enabled: boolean) {
  return useQuery<Ops[O]["output"], Refused>({
    queryKey: ["would answer", op, input] as QueryKey,
    queryFn: async () => (await ask(op, input, { preview: true })).output as Ops[O]["output"],
    retry: false,
    networkMode: "always",
    enabled,
  });
}

/** The reads behind what is on screen now, for showing an agent how to make them (MCP-4). */
export function useReadsOnScreen(): { op: OpName; input: unknown }[] {
  const cache = useQueryClient().getQueryCache();
  return cache
    .findAll({ type: "active" })
    .map((q) => ({ op: q.queryKey[0] as OpName, input: q.queryKey[1] }))
    .filter((q) => q.op in ops);
}

/**
 * How the service is, asked every minute, because nothing that happens in it says so (ADM-12).
 * While it cannot say, `data` is what it said last.
 */
export function useStatus() {
  return useQuery<Ops["status.get"]["output"], Refused>({
    queryKey: ["status"],
    // It is about the server, and another one each time.
    meta: { apart: true },
    queryFn: () => call("status.get", {}),
    refetchInterval: (q) => (q.state.data?.all_working && !q.state.error ? 60_000 : 15_000),
    staleTime: 10_000,
  });
}

/**
 * Follows what happens and keeps what is on screen current (PR-18, MCP-5). The server sends each
 * answer again when it is another one. What it can not keep an eye on is read again here.
 */
export function useLive(): boolean {
  const client = useQueryClient();
  const [live, setLive] = useState(true);
  useEffect(() => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    // At once when it was quiet. While much happens, twice a second and never put off further.
    let last = 0;
    /** Whether everything was read since the connection began. */
    let opened = false;
    const refresh = () => {
      timer ??= setTimeout(() => {
        timer = undefined;
        last = Date.now();
        // What is about one's own account happens elsewhere. It is read again on coming back to the page.
        const old = client.getQueryCache().findAll({ type: "active", predicate: (q) => !isApart(q) && !isCurrent(q) && !(opened && ofAccount(q.queryKey[0])) });
        // An answer that is on its way may still turn out to be kept current. To ask again before it
        // is there would only add to the work of a server that is slow already.
        const coming = new Set(old.filter((q) => q.state.fetchStatus === "fetching"));
        opened = true;
        void readAgain(client, (q) => old.includes(q) && !coming.has(q));
        if (coming.size > 0) refresh();
      }, Math.max(30, last + 500 - Date.now()));
    };
    // The server starts from the end of the log, and resumes from the last event after a break.
    let source: EventSource | undefined;
    const forget = () => {
      connection += 1;
      current.clear();
      sentAt.clear();
      heard = 0;
    };
    following = client;
    let wanted = false;
    const connect = () => {
      if (!wanted) return;
      source?.close();
      const name = crypto.randomUUID();
      // What is asked from here on can already belong to it.
      page = name;
      forget();
      source = new EventSource(`/api/v1/${org()}/follow?page=${name}`);
      source.onmessage = refresh;
      source.addEventListener("read", (e: MessageEvent<string>) => sent(client, e.data));
      source.addEventListener("upto", (e: MessageEvent<string>) => upTo(e.data));
      source.addEventListener("acted", (e: MessageEvent<string>) => {
        heard = Math.max(heard, Number(e.data));
      });
      source.onopen = () => {
        // Not there if the browser connected again by itself, after what is below.
        page = name;
        opened = false;
        setLive(true);
        refresh();
      };
      source.onerror = () => {
        setLive(false);
        page = undefined;
        forget();
        // The browser tries again by itself, except after an answer it did not expect.
        if (source?.readyState === EventSource.CLOSED) again = setTimeout(connect, 3000);
      };
    };
    let again: ReturnType<typeof setTimeout> | undefined;
    // A connection that went silent is only noticed late, so believe the device.
    const lost = () => setLive(false);
    reconnect = connect;
    const leave = whileNeeded(
      `connected unseen ${org()}`,
      () => {
        wanted = true;
        connect();
      },
      () => {
        wanted = false;
        clearTimeout(again);
        source?.close();
        page = undefined;
        forget();
      },
    );
    addEventListener("online", connect);
    addEventListener("offline", lost);
    return () => {
      clearTimeout(timer);
      clearTimeout(again);
      removeEventListener("online", connect);
      removeEventListener("offline", lost);
      reconnect = () => undefined;
      leave();
    };
  }, [client]);
  return live;
}

export async function signOut(): Promise<void> {
  await send("/auth/sign-out", {});
  // The next person here is perhaps another one.
  forgetKept();
}

/** The steps by which a person shows that it is them. Nobody can do these for them (MCP-3). */
type Steps = {
  start: object;
  email: { email: string };
  "email/check": { code: string };
  "email/add": object;
  passkey: { new?: boolean };
  "passkey/add": { name?: string; passkey: string; client: string; attestation: string };
  "passkey/check": { id: string; client: string; authenticator: string; signature: string };
  password: { email: string; password: string };
  "password/code": { code: string };
  "password/new": object;
  "password/set": { name?: string; password: string; code: string };
  recover: { code?: string };
};
type Answers = {
  /** Whether nobody uses this Plumbline yet, and whether its mail is only printed where it runs. */
  start: { new: boolean; prints_mail: boolean };
  "email/check": { account: boolean };
  passkey: { challenge: string; site: string; user: string };
  "passkey/add": { recovery_code?: string };
  "password/new": { secret: string; address: string };
  "password/set": { recovery_code?: string };
  recover: { ready: boolean; at?: number };
};
export async function auth<S extends keyof Steps>(step: S, input: Steps[S]): Promise<S extends keyof Answers ? Answers[S] : unknown> {
  return (await send(`/auth/${step}`, input)) as S extends keyof Answers ? Answers[S] : unknown;
}
/** Where an organization's identity provider takes over. It comes back to `then`. */
export const singleSignOn = (name: string, then: string, confirm = false): string =>
  `/auth/sso/${encodeURIComponent(name)}?then=${encodeURIComponent(then)}${confirm ? "&confirm=1" : ""}`;
/** Keeps the secret an identity provider gave for Plumbline. Nobody can read it back. */
export async function keepProviderSecret(secret: string): Promise<void> {
  await send(`/auth/sso/${org()}/secret`, { secret });
}

/** Something random that only whoever is given it knows, and the SHA-256 of it. */
export type Secret = { text: string; hash: string };
const hex = (bytes: Uint8Array): string => [...bytes].map((b) => b.toString(16).padStart(2, "0")).join("");
export async function secret(): Promise<Secret> {
  const text = hex(crypto.getRandomValues(new Uint8Array(32)));
  return { text, hash: hex(new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text)))) };
}
/** What this organization calls itself to programs that connect. It proves to them who answered. */
export async function issuer(): Promise<string> {
  const response = await fetch(`/.well-known/oauth-authorization-server/oauth/${org()}`);
  return ((await response.json()) as { issuer: string }).issuer;
}

/** The same request for an agent (MCP-4). */
export const asMcp = (op: OpName, input: unknown): string => mcp(op, input as object);
export const titleOf = (op: OpName): string => t(ops[op].title);
/** A sentence from the server, for people. It names operations as agents do, and people know them by the words on buttons. */
export const plainly = (sentence: string): string => fromServer(sentence).replace(/\b[a-z]+\.[a-z_]+\b/g, (name) => (name in ops ? t("“{name}”", { name: titleOf(name as OpName) }) : name));

/**
 * `useRead` for what is kept up to date in parts, such as a conversation, of which only what
 * changed is asked for. `gather` makes the calls and returns everything known.
 */
export function useGathered<O extends OpName, T>(op: O, input: Ops[O]["input"], gather: () => Promise<T>, enabled = true) {
  return useQuery<T, Refused>({
    queryKey: keyOf(op, input),
    queryFn: gather,
    retry: (_, e) => again(e),
    retryDelay: (n) => Math.min(500 * 2 ** n, 5000),
    networkMode: "always",
    structuralSharing: false,
    enabled,
  });
}
/** The shape of an input or of an event, as JSON Schema. Only the parts that forms use. */
export type Shape = { type?: string | string[]; description?: string; properties?: Record<string, Shape>; required?: string[] };
export type Catalog = { ops: { name: OpName; input: Shape }[]; events: { kind: string; about: string; data: Shape }[] };
/** What can happen in Plumbline, and what each operation asks for. It changes only with the server. */
export function useCatalog() {
  return useQuery<Catalog, Error>({
    queryKey: ["catalog"] as QueryKey,
    queryFn: async () => (await fetch("/api/catalog")).json() as Promise<Catalog>,
    staleTime: Number.POSITIVE_INFINITY,
  });
}

/** Whether the server has another release of this app than the one that is open here. */
export async function isReplaced(): Promise<boolean> {
  const mine = document.querySelector('script[type="module"][src]')?.getAttribute("src");
  const page = await fetch("/", { cache: "no-store" }).then(
    (r) => (r.ok ? r.text() : ""),
    () => "",
  );
  return mine != null && page !== "" && !page.includes(mine);
}
