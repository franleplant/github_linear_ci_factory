// Words, numbers and times on screen (QUAL-9). English is the source: a text is its own key, so
// code stays readable and a missing translation shows English instead of nothing.
//
// Another language is one JSON file in `src/languages`, from English text to translated text.
// `web/check/text.ts` finds text on screen that did not go through `t`.
import type { ReactNode } from "react";
import { amount, date, fromNow, listed, pluralOf } from "./formats";
import { byShape } from "./sentences";

type Catalog = Record<string, string>;
const files = import.meta.glob<Catalog>("./languages/*.json", { import: "default" });

/** Made-up languages that show what was not translated, and what breaks from right to left. */
const PSEUDO: Record<string, "ltr" | "rtl"> = { "en-XA": "ltr", "ar-XB": "rtl" };

let catalog: Catalog = {};
let code = "en";

export const language = (): string => code;
export const languages = (): string[] => ["en", ...Object.keys(files).map((f) => f.split("/").pop()?.replace(".json", "") ?? "")];

/** Called once, before anything is shown. Changing the language loads the page again. */
export async function loadLanguage(wanted: string): Promise<void> {
  const file = files[`./languages/${wanted}.json`];
  if (file) catalog = await file();
  code = file || wanted in PSEUDO ? wanted : "en";
  const root = document.documentElement;
  root.lang = code;
  root.dir = PSEUDO[code] ?? (/^(ar|fa|he|ur|yi|ps|sd|ug|dv)\b/.test(code) ? "rtl" : "ltr");
}

const LETTERS = "ȧƀƈḓḗƒɠħīĵķŀḿƞǿƥɋřşŧŭṽẇẋẏẑ";
const accented = (s: string): string =>
  s
    .split(/(\{\w+\})/)
    .map((part) => (part.startsWith("{") ? part : part.replace(/[a-z]/g, (c) => LETTERS[c.charCodeAt(0) - 97] ?? c)))
    .join("");

function translated(source: string): string {
  if (code in PSEUDO) return `⟦${accented(source)}⟧`;
  return catalog[source] ?? source;
}

type Values = Record<string, string | number>;
const show = (v: string | number): string => (typeof v === "number" ? number(v) : v);

/** A text on screen. Names in braces are filled in: `t("Held by {name}", { name })`. */
export function t(source: string, values: Values = {}): string {
  return translated(source).replace(/\{(\w+)\}/g, (all, k: string) => (k in values ? show(values[k] ?? "") : all));
}

/** A sentence the server wrote, such as a refusal. */
export const fromServer = (sentence: string): string => (code in PSEUDO ? translated(sentence) : byShape(catalog, sentence));

/** The form that goes with a number: `plural(n, { one: "{n} ticket", other: "{n} tickets" })`. */
export function plural(n: number, forms: Partial<Record<Intl.LDMLPluralRule, string>> & { other: string }, values: Values = {}): string {
  // A language with more forms than English lists them as `text [few]`.
  const rule = pluralOf(locale(), n);
  const source = forms[rule] ?? forms.other;
  const special = catalog[`${forms.other} [${rule}]`];
  return special ? special.replace(/\{(\w+)\}/g, (_, k: string) => show(k === "n" ? n : (values[k] ?? ""))) : t(source, { n, ...values });
}

/** The same as `t`, where what is filled in can be a link or another element. */
export function rich(source: string, values: Record<string, ReactNode>): ReactNode[] {
  return fill(translated(source), values);
}

/** Puts elements into a text that is translated already. */
export function fill(text: string, values: Record<string, ReactNode>): ReactNode[] {
  // In a made-up language each piece is marked by itself, because each is a text of its own.
  const parts = (code in PSEUDO ? text.replace(/^⟦|⟧$/g, "") : text).split(/\{(\w+)\}/);
  return parts.map((part, i) => (i % 2 ? values[part] : code in PSEUDO && part ? `⟦${part}⟧` : part));
}

export const locale = (): string | undefined => (code === "en" || code in PSEUDO ? navigator.language : code);

export const number = (n: number, options?: Intl.NumberFormatOptions): string => {
  const all = amount(locale(), options).format(n);
  // A unit is written in the language too.
  return code in PSEUDO && options?.style === "unit" ? `⟦${all}⟧` : all;
};
export const list = (items: string[]): string => {
  const all = listed(locale() ?? "en", items);
  return code in PSEUDO ? `⟦${all}⟧` : all;
};

/** The full moment, in the viewer's time zone, which it names. */
export const fullTime = (at: number): string => date(locale(), { dateStyle: "full", timeStyle: "long" }, at);
export const shortDate = (at: number, now = Date.now()): string => {
  const sameYear = new Date(at).getFullYear() === new Date(now).getFullYear();
  return date(locale(), { month: "short", day: "numeric", ...(sameYear ? {} : { year: "numeric" }) }, at);
};
/** Two days with all that they share said once, such as "Jan 12 – 20, 2027". */
export function dayRange(from: number, to: number, now = Date.now()): string {
  const sameYear = [from, to].every((at) => new Date(at).getFullYear() === new Date(now).getFullYear());
  return new Intl.DateTimeFormat(locale(), { month: "short", day: "numeric", ...(sameYear ? {} : { year: "numeric" }) }).formatRange(from, to);
}
/** A moment in the viewer's language and time zone, with the parts that are asked for. */
export const moment = (at: number, parts: Intl.DateTimeFormatOptions): string => date(locale(), parts, at);
export const clock = (at: number): string => moment(at, { hour: "numeric", minute: "2-digit" });
/** The day of the calendar where the viewer is, as `YYYY-MM-DD`. In UTC it can be another one. */
export function dayAt(at = Date.now()): string {
  const d = new Date(at);
  return [String(d.getFullYear()).padStart(4, "0"), d.getMonth() + 1, d.getDate()].map((n) => String(n).padStart(2, "0")).join("-");
}

const UNITS: [Intl.RelativeTimeFormatUnit, number][] = [
  ["day", 86_400_000],
  ["hour", 3_600_000],
  ["minute", 60_000],
];
/** How long ago, or how long from now. After a week, the date. */
export function relative(at: number, now = Date.now()): string {
  const apart = at - now;
  if (Math.abs(apart) >= 7 * 86_400_000) return shortDate(at, now);
  const format = fromNow(locale());
  for (const [unit, size] of UNITS) if (Math.abs(apart) >= size) return format.format(Math.trunc(apart / size), unit);
  return format.format(0, "second");
}

/** How long ago in a column of times: 6m, 3h, 2d. After four weeks, the date. */
export function age(at: number, now = Date.now()): string {
  const apart = Math.max(0, now - at);
  if (apart >= 28 * 86_400_000) return shortDate(at, now);
  for (const [unit, size] of UNITS) if (apart >= size) return amount(locale(), { style: "unit", unit, unitDisplay: "narrow" }).format(Math.trunc(apart / size));
  return t("now");
}

/** A length of time, in its two largest units: 1 h 20 min. */
export function duration(ms: number): string {
  const s = Math.round(ms / 1000);
  const parts: [number, string][] = [
    [Math.floor(s / 86_400), "day"],
    [Math.floor((s % 86_400) / 3600), "hour"],
    [Math.floor((s % 3600) / 60), "minute"],
    [s % 60, "second"],
  ];
  const first = parts.findIndex(([n]) => n > 0);
  const used = first < 0 ? parts.slice(3) : parts.slice(first, first + 2).filter(([n]) => n > 0);
  return used.map(([n, unit]) => number(n, { style: "unit", unit, unitDisplay: "short" })).join(" ");
}

/** Names in the order a person looks for them: "Builder 2" stands before "Builder 10". */
export const inOrder = new Intl.Collator(undefined, { numeric: true }).compare;
