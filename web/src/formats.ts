// What writes dates and numbers takes about a tenth of a millisecond to make and hardly anything to
// use, and a page writes hundreds of them each time it is drawn. So each kind is made once (QUAL-1).
const made = new Map<string, unknown>();

function once<T>(kind: string, language: string | undefined, how: object | undefined, make: () => T): T {
  const key = JSON.stringify([kind, language, how]);
  const known = made.get(key) ?? make();
  made.set(key, known);
  return known as T;
}

/** Someone who travels with an open page sees the times of where they are, so that counts too. */
const zone = (at: number): string => `dates ${new Date().getTimezoneOffset()} ${new Date(at).getTimezoneOffset()}`;

export const date = (language: string | undefined, how: Intl.DateTimeFormatOptions, at: number): string =>
  once(zone(at), language, how, () => new Intl.DateTimeFormat(language, how)).format(at);
export const amount = (language: string | undefined, how?: Intl.NumberFormatOptions): Intl.NumberFormat =>
  once("numbers", language, how, () => new Intl.NumberFormat(language, how));
export const pluralOf = (language: string | undefined, n: number): Intl.LDMLPluralRule =>
  once("plurals", language, undefined, () => new Intl.PluralRules(language)).select(n);
export const listed = (language: string, items: string[]): string =>
  once("lists", language, undefined, () => new Intl.ListFormat(language, { type: "conjunction" })).format(items);
export const fromNow = (language: string | undefined): Intl.RelativeTimeFormat =>
  once("relative", language, undefined, () => new Intl.RelativeTimeFormat(language, { numeric: "auto" }));
