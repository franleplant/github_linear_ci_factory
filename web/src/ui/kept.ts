// What someone typed in a form and has not sent. It outlasts closing the form, loading the page again
// and a session that ends, in this tab alone, and only for whoever typed it.
import { org } from "../api/client";

export type Control = HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement;
export type Field = { name: string; value: string; base: string };

const isCheck = (c: Control): c is HTMLInputElement => c.type === "checkbox";
export const valueOf = (c: Control): string => (isCheck(c) ? String(c.checked) : c.value);
export const setValue = (c: Control, value: string): void => {
  if (isCheck(c)) c.checked = value === "true";
  else c.value = value;
};
export const baseOf = (c: Control): string => c.dataset.base ?? c.dataset.now ?? "";
export const controlsOf = (form: HTMLFormElement): Control[] => [...form.querySelectorAll<Control>("[data-now]")];

/** Like `setValue`, and whoever listens to the field hears of it. */
export function fill(c: Control, value: string): void {
  if (valueOf(c) === value) return;
  if (isCheck(c)) return c.click();
  const of = c instanceof HTMLSelectElement ? HTMLSelectElement : c instanceof HTMLTextAreaElement ? HTMLTextAreaElement : HTMLInputElement;
  // Set past React, which would otherwise take it for known and tell nobody.
  Object.getOwnPropertyDescriptor(of.prototype, "value")?.set?.call(c, value);
  c.dispatchEvent(new Event(c instanceof HTMLSelectElement ? "change" : "input", { bubbles: true }));
}

const PREFIX = "typed.";
const at = (who: string, what: string) => `${PREFIX}${org()}.${who}.${what}`;

/** Only where people write in sentences. The rest is quickly filled in again, and can hold secrets. */
export const isWorthKeeping = (form: HTMLFormElement): boolean => form.querySelector("textarea[data-now]:not(.mono)") !== null && !form.querySelector("input[type=password]");

export function readKept(who: string, what: string): unknown[] {
  try {
    return JSON.parse(sessionStorage.getItem(at(who, what)) ?? "[]") as unknown[];
  } catch {
    return [];
  }
}
export function keep(who: string, what: string, all: unknown[]): void {
  try {
    if (all.length > 0) sessionStorage.setItem(at(who, what), JSON.stringify(all));
    else sessionStorage.removeItem(at(who, what));
  } catch {
    // Without room for it, or where the browser allows none, it is only in the form.
  }
}
/** Whether anything typed waits to be sent. */
export const isAnyKept = (): boolean => {
  try {
    return Object.keys(sessionStorage).some((k) => k.startsWith(`${PREFIX}${org()}.`));
  } catch {
    return false;
  }
};
export function forgetKept(): void {
  try {
    for (const k of Object.keys(sessionStorage)) if (k.startsWith(PREFIX)) sessionStorage.removeItem(k);
  } catch {
    // Then nothing was kept either.
  }
}
