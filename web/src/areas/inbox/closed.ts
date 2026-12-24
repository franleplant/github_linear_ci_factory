// Alerts in this browser while Plumbline is closed (NAV-17). `public/alerts.js` shows them.
import { call, hashOf, org } from "../../api/client";
import type { Ops } from "../../api/ops.gen";

type Devices = Ops["inbox.devices"]["output"];

/** On an iPhone or iPad this is there once Plumbline was added to the Home Screen. */
export const canAlert = "serviceWorker" in navigator && "PushManager" in window && "Notification" in window;
/** Whether they were turned on here for this organization. */
const mark = () => `alerts ${org()}`;
export const isAlerted = (): boolean => canAlert && localStorage.getItem(mark()) !== null;

const inBase64 = (b: ArrayBuffer | null): string =>
  btoa(String.fromCharCode(...new Uint8Array(b ?? new ArrayBuffer(0))))
    .replaceAll("+", "-")
    .replaceAll("/", "_")
    .replace(/=+$/, "");
const fromBase64 = (s: string) => Uint8Array.from(atob(s.replaceAll("-", "+").replaceAll("_", "/")), (c) => c.charCodeAt(0));

/** What this browser is called, for a list that also has their others. */
function name(): string {
  const it = navigator.userAgent;
  const find = (all: [RegExp, string][]) => all.find(([is]) => is.test(it))?.[1];
  const program = find([[/Edg\//, "Edge"], [/OPR\//, "Opera"], [/Firefox\//, "Firefox"], [/Chrome\//, "Chrome"], [/Safari\//, "Safari"]]);
  const on = find([[/iPhone/, "iPhone"], [/iPad/, "iPad"], [/Android/, "Android"], [/Mac OS X/, "Mac"], [/Windows/, "Windows"], [/CrOS/, "ChromeOS"], [/Linux/, "Linux"]]);
  return [program, on].filter(Boolean).join(", ") || "Browser";
}

async function subscribe(key: string, whole?: boolean): Promise<Devices> {
  await navigator.serviceWorker.register("/alerts.js");
  const { pushManager } = await navigator.serviceWorker.ready;
  // One made for another key, as after the server got a new one, gets nothing any more.
  const old = await pushManager.getSubscription();
  if (old && inBase64(old.options.applicationServerKey) !== key) await old.unsubscribe();
  const s = await pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: fromBase64(key) });
  // Marked first: the list on screen is read again as soon as the server has it, and has to know this one.
  localStorage.setItem(mark(), await idOf(s.endpoint));
  try {
    return await call("inbox.add_device", { name: name(), address: s.endpoint, key: inBase64(s.getKey("p256dh")), secret: inBase64(s.getKey("auth")), ...(whole === undefined ? {} : { whole }) });
  } catch (e) {
    noLongerHere();
    throw e;
  }
}
/** What the server calls the browser at an address. */
const idOf = async (address: string): Promise<string> => (await hashOf(address)).slice(0, 12);
/** Whether this is the one that is used now. */
export const isHere = (id: string): boolean => localStorage.getItem(mark()) === id;

/** Asks for permission if there is none yet, and ends with an alert to see that it works. False if it was refused. */
export async function alertHere(key: string, whole: boolean): Promise<boolean> {
  if ((await Notification.requestPermission()) !== "granted") return false;
  const all = await subscribe(key, whole);
  const here = all.items.find((d) => isHere(d.id));
  if (here) await call("inbox.test_alert", { device: here.id });
  return true;
}
export function noLongerHere(): void {
  localStorage.removeItem(mark());
}

/** Each time that Plumbline opens: a browser can change its address, and the server its key. */
export async function renew(): Promise<void> {
  if (!isAlerted()) return;
  const all = await call("inbox.devices", {});
  const known = all.items.some((d) => isHere(d.id));
  const { pushManager } = await navigator.serviceWorker.register("/alerts.js");
  const now = await pushManager.getSubscription();
  const isSame = now && all.public_key && inBase64(now.options.applicationServerKey) === all.public_key && isHere(await idOf(now.endpoint));
  if (isSame && known) return;
  // It was taken off the list from elsewhere, or alerts are not allowed any more.
  if ((isSame && !known) || !all.public_key || Notification.permission !== "granted") return noLongerHere();
  await subscribe(all.public_key);
}
