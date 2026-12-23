// The only file that talks to the server, so everything the screen can do is an operation, and
// every operation is also an MCP tool (G15). `scripts/check.sh` fails if another file calls fetch.
import { type QueryKey, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";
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

const OFFLINE: Refusal = { code: "offline", message: "Plumbline cannot be reached. It will be tried again." };

async function send(path: string, body: unknown, headers: Record<string, string> = {}): Promise<unknown> {
  let response: Response;
  try {
    const init = { method: "POST", headers: { "content-type": "application/json", ...headers }, body: JSON.stringify(body) };
    response = await fetch(path, init);
  } catch {
    throw new Refused(OFFLINE);
  }
  const text = await response.text();
  let answer: unknown;
  try {
    answer = JSON.parse(text);
  } catch {
    answer = { code: "broken", message: text || response.statusText };
  }
  if (!response.ok) throw new Refused(answer as Refusal);
  return answer;
}

/** Keeps a file as your own, to then use by its `id`. */
export async function upload(file: File): Promise<Ops["files.put"]["output"]> {
  let response: Response;
  try {
    response = await fetch(`/files/${org()}?name=${encodeURIComponent(file.name)}`, { method: "POST", body: file });
  } catch {
    throw new Refused(OFFLINE);
  }
  const answer: unknown = await response.json();
  if (!response.ok) throw new Refused(answer as Refusal);
  return answer as Ops["files.put"]["output"];
}
/** Where an image, a video or a download comes from. */
export const fileUrl = (id: string): string => `/files/${org()}/${id}`;

export async function call<O extends OpName>(org: string, op: O, input: Ops[O]["input"], key?: string): Promise<Ops[O]["output"]> {
  const answer = await send(`/api/v1/${org}/${op}`, input, key ? { "idempotency-key": key } : {});
  return (answer as { output: Ops[O]["output"] }).output;
}

const again = (e: unknown) => e instanceof Refused && ["offline", "unavailable"].includes(e.refusal.code);

export const org = (): string => localStorage.getItem("org") ?? "";

/** What a view shows. It stays current by itself while `useLive` is mounted. */
export function useRead<O extends OpName>(op: O, input: Ops[O]["input"], enabled = true) {
  return useQuery<Ops[O]["output"], Refused>({
    queryKey: [op, input] as QueryKey,
    // Some things can be read without signing in, whatever the organization is called.
    queryFn: () => call(org() || "public", op, input),
    retry: (n, e) => again(e) && n < 5,
    enabled,
  });
}

/** An action. A lost reply is retried with the same key, so it never happens twice. */
export function useAct<O extends OpName>(op: O, input?: Ops[O]["input"]) {
  const client = useQueryClient();
  useOffer(op, input);
  return useMutation<Ops[O]["output"], Refused, Ops[O]["input"]>({
    mutationFn: async (input) => {
      const key = crypto.randomUUID();
      for (let n = 0; ; n++) {
        try {
          return await call(org(), op, input, key);
        } catch (e) {
          if (!again(e) || n === 4) throw e;
          await new Promise((r) => setTimeout(r, 200 * 2 ** n));
        }
      }
    },
    onSettled: () => client.invalidateQueries(),
  });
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
    const source = new EventSource(`/api/v1/${org()}/follow`);
    source.onmessage = refresh;
    source.onopen = () => {
      setLive(true);
      refresh();
    };
    source.onerror = () => setLive(false);
    return () => {
      clearTimeout(timer);
      source.close();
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
  localStorage.removeItem("org");
}

export type Call = { op: OpName; input: object };

/** The actions the page on screen offers now. */
const offers = new Set<{ current: Call }>();
function useOffer(op: OpName, input?: object) {
  // Without an input yet, what has to be filled in is shown by name.
  const blank = () => Object.fromEntries(ops[op].needs.map((f) => [f, f.toUpperCase()]));
  const offer = useRef<Call>({ op, input: {} });
  offer.current = { op, input: input ?? blank() };
  useEffect(() => {
    offers.add(offer);
    return () => void offers.delete(offer);
  }, []);
}

/** Everything the page on screen reads and offers, for showing as calls (MCP-4). */
export function useCalls(): { reads: Call[]; acts: Call[] } {
  const active = useQueryClient().getQueryCache().findAll({ type: "active" });
  const once = (calls: Call[]) => [...new Map(calls.map((c) => [JSON.stringify([c.op, c.input]), c])).values()];
  return {
    reads: once(active.map((q) => ({ op: q.queryKey[0] as OpName, input: q.queryKey[1] as object }))),
    acts: once([...offers].map((o) => o.current)),
  };
}

export const asMcp = <O extends OpName>(op: O, input: Ops[O]["input"]): string => mcp(op, input);
export const titleOf = (op: OpName): string => ops[op].title;
