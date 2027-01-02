// Questions of one kind, such as all refunds that a workflow asks about, and which of them is unlike the others.
import type { Need } from "../../api/ops.gen.ts";

/** With fewer it is as quick to open each. */
const FEW = 3;
/** Changes that are to be taken back together for one reason. That is one decision, however few they are. */
export const isTakenBack = (n: Need): boolean => n.alike?.key.startsWith("taken_back:") ?? false;
/** So many times what is usual among them is unlike the others, once there are enough to say what is usual. */
const FAR = 5;
const ENOUGH = 4;

/** What needs someone, or several questions of one kind in the place of the first. */
export type Item = Need & { each?: Need[] };

export function gather(needs: Need[]): Item[] {
  const by = new Map<string, Need[]>();
  for (const n of needs) if (n.alike) by.set(n.alike.key, [...(by.get(n.alike.key) ?? []), n]);
  const done = new Set<string>();
  return needs.flatMap((n): Item[] => {
    const each = (n.alike && by.get(n.alike.key)) || [];
    if (!n.alike || each.length < (isTakenBack(n) ? 2 : FEW)) return [n];
    if (done.has(n.alike.key)) return [];
    done.add(n.alike.key);
    return [{ ...n, urgent: each.some((e) => e.urgent), each }];
  });
}

const NUMBER = "\\d[\\d.,'\u00a0\u202f]*(?<=\\d)";
const NAMES: Record<string, string> = { "€": "euro", eur: "euro", euro: "euro", euros: "euro", $: "dollar", usd: "dollar", dollar: "dollar", dollars: "dollar", "£": "pound", gbp: "pound", pound: "pound", pounds: "pound", "¥": "yen", jpy: "yen", yen: "yen", chf: "franc" };
const MONEY = new RegExp(`([€$£¥])\\s?(${NUMBER})|(${NUMBER})\\s?([€$£¥]|(?:eur|euros?|usd|dollars?|gbp|pounds?|jpy|yen|chf)\\b)`, "giu");

/** A dot or comma with one or two digits after it at the end parts off the cents. All others only group digits. */
function value(text: string): number {
  const [, whole = text, cents = ""] = /^(.*)[.,](\d{1,2})$/.exec(text) ?? [];
  return Number(`${whole.replace(/\D/g, "")}.${cents || 0}`);
}
type Amount = { of: string; value: number; text: string };
/** The largest amount of money that a text names. */
export function amount(text: string): Amount | undefined {
  const all = [...text.matchAll(MONEY)].map((m): Amount => ({ of: NAMES[(m[1] ?? m[4] ?? "").toLowerCase()] ?? "", value: value(m[2] ?? m[3] ?? ""), text: m[0] }));
  return all.reduce<Amount | undefined>((most, a) => (most && most.value >= a.value ? most : a), undefined);
}

/** Why one of them needs a look of its own: it is about far more money than is usual, or nothing was found out for
 * it. Of work that is said to be done: something is left all the same, an answer behind it was changed since, it rests on a guess, nothing was said, there is nothing to see, or its agent is new and most others are not. */
export type Unlike = { amount: string } | "nothing_found" | "changed" | "left" | "guessed" | "says_nothing" | "shows_nothing" | "first";
/** What an agent made for it can be looked at. */
const shows = (n: Need): boolean => n.handed_in != null && (n.handed_in.evidence || n.handed_in.made.length > 0);
export function unlike(needs: Need[]): Map<string, Unlike> {
  const out = new Map<string, Unlike>();
  if (needs.every(isTakenBack)) return out;
  if (needs.every((n) => n.handed_in)) {
    const known = needs.filter((n) => !n.handed_in?.first).length * 2 > needs.length;
    const most = needs.filter(shows).length * 2 > needs.length;
    for (const n of needs) {
      if (n.handed_in?.changed?.length) out.set(n.about, "changed");
      else if (n.handed_in?.left.length) out.set(n.about, "left");
      else if (n.handed_in?.assumed?.length) out.set(n.about, "guessed");
      else if (!n.said) out.set(n.about, "says_nothing");
      else if (most && !shows(n)) out.set(n.about, "shows_nothing");
      else if (known && n.handed_in?.first) out.set(n.about, "first");
    }
    return out;
  }
  const found = needs.filter((n) => n.said);
  if (found.length * 2 > needs.length) for (const n of needs) if (!n.said) out.set(n.about, "nothing_found");
  const money = found.flatMap((n) => {
    const a = amount(n.said ?? "");
    return a ? [{ about: n.about, ...a }] : [];
  });
  for (const m of money) {
    const others = money.filter((x) => x !== m && x.of === m.of).map((x) => x.value).sort((a, b) => a - b);
    const usual = others[Math.floor(others.length / 2)];
    if (usual !== undefined && others.length + 1 >= ENOUGH && m.value > FAR * usual) out.set(m.about, { amount: m.text });
  }
  return out;
}
