// Notifications of the browser, for what someone chose to be shown that way (NAV-4).
import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { useNavigate } from "react-router";
import { org, useRead } from "../../api/client";
import type { InboxArrival } from "../../api/ops.gen";
import { fromServer } from "../../text";
import { useKinds, useNames } from "../../ui";
import { canAlert, isAlerted, renew } from "./closed";

export const canNotify = "Notification" in window;
const listeners = new Set<() => void>();
const now = (): NotificationPermission => (canNotify ? Notification.permission : "denied");
export async function mayNotify(): Promise<void> {
  await Notification.requestPermission();
  for (const l of listeners) l();
}
export const useMayNotify = (): NotificationPermission =>
  useSyncExternalStore((l) => {
    listeners.add(l);
    return () => listeners.delete(l);
  }, now);

const IN_FRONT = "in-front";
/** Whether a tab of Plumbline is what the person looks at. Then the page itself shows it. */
async function isLooking(): Promise<boolean> {
  if (document.hasFocus()) {
    localStorage.setItem(IN_FRONT, String(Date.now()));
    return true;
  }
  await new Promise((r) => setTimeout(r, 500));
  return Date.now() - Number(localStorage.getItem(IN_FRONT) ?? 0) < 3000;
}

/** Shows what arrives. Mounted once, by the shell. */
export function Arrivals() {
  // Where alerts also come while Plumbline is closed, those are the only ones.
  const allowed = useMayNotify() === "granted" && !isAlerted();
  const [after, setAfter] = useState<number>();
  const { data } = useRead("inbox.arrived", { after: after ?? null }, allowed);
  const go = useNavigate();
  const kinds = useKinds();
  const names = useNames();
  const shown = useRef(new Set<string>());
  useEffect(() => {
    if (!canAlert) return;
    // Nothing is lost if it fails: it is tried again the next time that Plumbline opens.
    void renew().catch(() => undefined);
    const opened = (e: MessageEvent<{ open?: string }>) => e.data.open && void go(e.data.open);
    navigator.serviceWorker.addEventListener("message", opened);
    return () => navigator.serviceWorker.removeEventListener("message", opened);
  }, []);
  useEffect(() => {
    if (!data) return;
    const fresh = data.items.filter((i) => !shown.current.has(`${i.seq} ${i.about} ${i.what}`));
    // At first it only learns where to begin. After that it asks again from the same place, because
    // asking from each new position would ask once for everything that happens anywhere.
    if (after === undefined) setAfter(data.seen);
    for (const i of fresh) shown.current.add(`${i.seq} ${i.about} ${i.what}`);
    if (fresh.length === 0) return;
    const show = (i: InboxArrival) => {
      const what = fromServer(i.what);
      const n = new Notification(i.title ?? i.about, {
        body: i.by ? `${names(i.by.member)}: ${what}` : what,
        // Every tab has the same name for it, so it is shown once.
        tag: `${org()} ${i.about}`,
      });
      n.onclick = () => {
        window.focus();
        n.close();
        const [kind = "", id = ""] = i.about.split(":");
        const to = kinds.find((k) => k.kind === kind)?.to(id);
        void go(to ?? "/inbox");
      };
    };
    void isLooking().then((looking) => {
      if (!looking) fresh.forEach(show);
    });
  }, [data]);
  return null;
}
