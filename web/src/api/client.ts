// The only file that talks to the server, so everything the screen can do is an operation, and
// every operation is also an MCP tool (G15). `scripts/check.sh` fails if another file calls fetch.
import { type QueryKey, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { fromServer, t } from "../text";
import { type OpName, type Ops, ops } from "./ops.gen";

export type Refusal = { code: string; message: string; detail?: unknown };

export class Refused extends Error {
  readonly refusal: Refusal;
  constructor(refusal: Refusal) {
    super(refusal.message);
    this.refusal = refusal;
  }
}

const offline = (): Refusal => ({ code: "offline", message: t("Plumbline cannot be reached. Check your connection. It is tried again by itself.") });

const translated = (r: Refusal): Refusal => ({ ...r, message: fromServer(r.message) });

async function send(path: string, body: unknown, headers: Record<string, string> = {}): Promise<unknown> {
  let response: Response;
  let text: string;
  try {
    const init = { method: "POST", headers: { "content-type": "application/json", ...headers }, body: JSON.stringify(body) };
    response = await fetch(path, init);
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
    response = await fetch(`/files/${org()}?name=${encodeURIComponent(file.name)}`, { method: "POST", body: file });
  } catch {
    throw new Refused(offline());
  }
  const answer: unknown = await response.json();
  if (!response.ok) throw new Refused(translated(answer as Refusal));
  return answer as Ops["files.put"]["output"];
}
/** Where an image, a video or a download comes from. */
export const fileUrl = (id: string): string => `/files/${org()}/${id}`;

/** How to make a change. */
export type Asking = {
  /** Repeating it with the same key has no further effect. */
  key?: string;
  /** Refuse if this object, such as `ticket:k3f9`, changed since this version. */
  expect?: { subject: string; version: number };
};
export type Happening = { kind: string; subject: string };

async function ask(op: OpName, input: unknown, asking: Asking & { preview?: boolean }): Promise<{ output: unknown; events: Happening[] }> {
  const headers: Record<string, string> = {};
  if (asking.key) headers["idempotency-key"] = asking.key;
  if (asking.expect) headers["expect-version"] = `${asking.expect.subject}@${asking.expect.version}`;
  if (asking.preview) headers.preview = "true";
  return (await send(`/api/${org()}/${op}`, input, headers)) as { output: unknown; events: Happening[] };
}

export async function call<O extends OpName>(op: O, input: Ops[O]["input"], asking: Asking = {}): Promise<Ops[O]["output"]> {
  return (await ask(op, input, asking)).output as Ops[O]["output"];
}

const again = (e: unknown) => e instanceof Refused && ["offline", "unavailable"].includes(e.refusal.code);

/** The organization on screen. It is the first part of every address, so a link says where it leads. */
export const org = (): string => decodeURIComponent(location.pathname.split("/")[1] ?? "");
/** The one used last in this browser, for an address that names none. */
export const lastOrg = (): string => localStorage.getItem("org") ?? "";

/** What a view shows. It stays current by itself while `useLive` is mounted. */
export function useRead<O extends OpName>(op: O, input: Ops[O]["input"], enabled = true) {
  return useQuery<Ops[O]["output"], Refused>({
    queryKey: [op, input] as QueryKey,
    queryFn: () => call(op, input),
    retry: (_, e) => again(e),
    retryDelay: (n) => Math.min(500 * 2 ** n, 5000),
    networkMode: "always",
    enabled,
  });
}

/**
 * The same for a read that is kept up to date in parts, such as a conversation, of which only what
 * changed is asked for. `gather` makes the calls and returns everything known.
 */
export function useGathered<O extends OpName, T>(op: O, input: Ops[O]["input"], gather: () => Promise<T>, enabled = true) {
  return useQuery<T, Refused>({
    queryKey: [op, input] as QueryKey,
    queryFn: gather,
    retry: (_, e) => again(e),
    retryDelay: (n) => Math.min(500 * 2 ** n, 5000),
    networkMode: "always",
    structuralSharing: false,
    enabled,
  });
}

/** Carries out any action. A lost reply is retried with the same key, so it never happens twice. */
export function useStart(): <O extends OpName>(op: O, input: Ops[O]["input"], asking?: Asking) => Promise<Ops[O]["output"]> {
  const client = useQueryClient();
  return async (op, input, asking = {}) => {
    const key = asking.key ?? crypto.randomUUID();
    try {
      for (let n = 0; ; n++) {
        try {
          return await call(op, input, { ...asking, key });
        } catch (e) {
          if (!again(e) || n === 4) throw e;
          await new Promise((r) => setTimeout(r, 200 * 2 ** n));
        }
      }
    } finally {
      void client.invalidateQueries();
    }
  };
}

/** One action, and how it is going. */
export function useAct<O extends OpName>(op: O, asking: Pick<Asking, "expect"> = {}) {
  const start = useStart();
  return useMutation<Ops[O]["output"], Refused, Ops[O]["input"]>({ mutationFn: (input) => start(op, input, asking), networkMode: "always" });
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

/** The reads behind what is on screen now, for showing an agent how to make them (MCP-4). */
export function useReadsOnScreen(): { op: OpName; input: unknown }[] {
  const cache = useQueryClient().getQueryCache();
  return cache
    .findAll({ type: "active" })
    .map((q) => ({ op: q.queryKey[0] as OpName, input: q.queryKey[1] }))
    .filter((q) => q.op in ops);
}

/** Follows what happens and refreshes what is on screen (PR-18, MCP-5). */
export function useLive(): boolean {
  const client = useQueryClient();
  const [live, setLive] = useState(true);
  useEffect(() => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    const refresh = () => {
      clearTimeout(timer);
      timer = setTimeout(() => void client.invalidateQueries(), 30);
    };
    // The server starts from the end of the log, and resumes from the last event after a break.
    let source: EventSource | undefined;
    const connect = () => {
      source?.close();
      source = new EventSource(`/api/${org()}/follow`);
      source.onmessage = refresh;
      source.onopen = () => {
        setLive(true);
        refresh();
      };
      source.onerror = () => {
        setLive(false);
        // The browser tries again by itself, except after an answer it did not expect.
        if (source?.readyState === EventSource.CLOSED) again = setTimeout(connect, 3000);
      };
    };
    let again: ReturnType<typeof setTimeout> | undefined;
    // A connection that went silent is only noticed late, so believe the device.
    const lost = () => setLive(false);
    connect();
    addEventListener("online", connect);
    addEventListener("offline", lost);
    return () => {
      clearTimeout(timer);
      clearTimeout(again);
      removeEventListener("online", connect);
      removeEventListener("offline", lost);
      source?.close();
    };
  }, [client]);
  return live;
}

export async function signIn(name: string, token: string): Promise<void> {
  await send(`/sign-in/${name}`, { token });
  localStorage.setItem("org", name);
}
export async function signOut(): Promise<void> {
  await send("/sign-out", {});
}

/** The same request for an agent (MCP-4). */
export function asMcp(op: OpName, input: unknown): string {
  const params = { name: op.replaceAll(".", "_"), arguments: input };
  return JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params }, null, 2);
}
export const titleOf = (op: OpName): string => t(ops[op].title);
