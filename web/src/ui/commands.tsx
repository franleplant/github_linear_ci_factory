// Everything that can be done on the page now, for the command menu and the keyboard (NAV-7).
// `Act` adds itself, so an action on screen is always in the menu too.
import { createContext, type ReactNode, useContext, useEffect, useLayoutEffect, useRef, useSyncExternalStore } from "react";
import type { OpName } from "../api/ops.gen";
import { prefs } from "./prefs";

export type Command = {
  id: string;
  name: string;
  /** Other words that people look for it by. */
  also?: string | undefined;
  /** One letter, two in a row such as `g t`, or `mod+k`. */
  keys?: string | undefined;
  icon?: ReactNode;
  /** The operation it carries out, for showing an agent how (MCP-4). */
  request?: { op: OpName; input: unknown };
  /** What a sentence that someone typed would begin, such as "New ticket “…”". `run` gets the sentence then. */
  named?: ((text: string) => string | undefined) | undefined;
  run: (words?: string) => void;
};

let commands: Command[] = [];
const listeners = new Set<() => void>();
const tell = () => {
  for (const l of listeners) l();
};
const subscribe = (l: () => void) => {
  listeners.add(l);
  return () => listeners.delete(l);
};
export const useCommands = (): Command[] => useSyncExternalStore(subscribe, () => commands);

/** Inside a row of a list there would be one of each action for every row, so they stay out. */
export const Repeated = createContext(false);

export function useCommand(c: Command | null): void {
  const latest = useRef(c);
  latest.current = c;
  const repeated = useContext(Repeated);
  const { id, name, keys, also } = c ?? {};
  // Together with what is on screen, and not a moment later: a letter must never answer what was there before.
  useLayoutEffect(() => {
    if (!id || !name || repeated) return;
    const mine: Command = { id, name, keys, also, icon: latest.current?.icon, ...(c?.request ? { request: c.request } : {}), ...(c?.named ? { named: c.named } : {}), run: (words) => latest.current?.run(words) };
    commands = [...commands, mine];
    tell();
    if (awaited && id.startsWith(awaited.id) && Date.now() < awaited.until) {
      const { words } = awaited;
      awaited = undefined;
      latest.current?.run(words);
    }
    return () => {
      commands = commands.filter((x) => x !== mine);
      tell();
    };
  }, [id, name, keys, also, repeated]);
}

/** What someone asked for before the page that can do it was there. */
let awaited: { id: string; words: string | undefined; until: number } | undefined;
/** Carries out the command whose `id` begins like this, now or once the page that has it is there, with the words it begins with. */
export function runWhenThere(id: string, words?: string): void {
  const there = commands.findLast((c) => c.id.startsWith(id));
  if (there) there.run(words);
  else awaited = { id, words, until: Date.now() + 10_000 };
}

/** A box to tick takes no letters. */
const typing = (e: KeyboardEvent): boolean =>
  e.target instanceof HTMLElement && (e.target.isContentEditable || e.target.matches("input:not([type=radio], [type=checkbox]), textarea, select, [role=textbox]"));

/** Listens for the keys of every command. Mounted once, by the shell. */
export function useKeys(): void {
  useEffect(() => {
    let first = "";
    let timer: ReturnType<typeof setTimeout> | undefined;
    const down = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.isComposing) return;
      const mod = e.metaKey || e.ctrlKey;
      const find = (keys: string) => commands.findLast((c) => c.keys === keys);
      let c: Command | undefined;
      if (mod) c = e.altKey || e.shiftKey ? undefined : find(`mod+${e.key.toLowerCase()}`);
      else if (!e.altKey && !typing(e) && prefs().letterKeys && e.key.length === 1) {
        // While a dialog is open, the page behind it does not answer.
        if (document.querySelector(".overlay:not([data-exiting]), [role=menu]:not([data-exiting] *)")) return;
        c = (first && find(`${first} ${e.key}`)) || find(e.key);
        clearTimeout(timer);
        first = c ? "" : e.key;
        timer = setTimeout(() => {
          first = "";
        }, 1000);
      }
      if (!c) return;
      e.preventDefault();
      c.run();
    };
    addEventListener("keydown", down);
    return () => {
      clearTimeout(timer);
      removeEventListener("keydown", down);
    };
  }, []);
}

const mac = /Mac|iPhone|iPad/.test(navigator.platform);
/** Keys as printed on them. `seen`: only for the eye, on a button that says its keys to a screen reader already. */
export function Keys(p: { keys: string; seen?: boolean }) {
  return (
    <kbd className="keys" aria-hidden={p.seen}>
      {p.keys.split(" ").map((k, i) => (
        <span key={i}>{k.startsWith("mod+") ? `${mac ? "⌘" : "Ctrl "}${k.slice(4).toUpperCase()}` : k.toUpperCase()}</span>
      ))}
    </kbd>
  );
}
