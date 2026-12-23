import { useEffect, useRef, useState } from "react";
import { fileBytes, useRead } from "../../api/client";
import type { CheckShown, Ops } from "../../api/ops.gen";
import { t } from "../../text";
import { Section } from "../../ui";

type Files = Ops["evidence.get"]["output"]["files"];
/** What is handed over in one go. More would keep the page busy. */
const MOST = 50_000_000;

/**
 * A repository's own view of a piece of evidence (EV-20). It runs in a frame with no name, no
 * storage and no network: the server says so with the page of the frame. It gets the evidence it is about, once it says that it is ready, and can
 * say how tall it is. Nothing else that it says is heard.
 */
export function Custom(p: { of: CheckShown; files: Files }) {
  const read = useRead("evidence.custom_view", { evidence: p.of.id });
  const frame = useRef<HTMLIFrameElement>(null);
  const [height, setHeight] = useState(320);
  const view = read.data?.view;
  const now = useRef(p);
  now.current = p;
  useEffect(() => {
    if (!view) return;
    let gone = false;
    const hear = async (e: MessageEvent) => {
      const to = frame.current?.contentWindow;
      if (!to || e.source !== to) return;
      const tall = Number(e.data?.height);
      if (tall > 0) setHeight(Math.min(Math.max(tall, 80), 4000));
      if (e.data === "empty") to.postMessage({ html: view.html }, "*");
      if (e.data !== "ready") return;
      const { of, files } = now.current;
      let left = MOST;
      const sent = [];
      for (const f of files) {
        left -= f.size;
        const bytes = left < 0 ? null : await fileBytes(f.id);
        sent.push({ name: f.name, bytes });
      }
      // The frame has no address of its own to send to. Only it can be the receiver.
      if (!gone) to.postMessage({ evidence: of, files: sent, dark: matchMedia("(prefers-color-scheme: dark)").matches }, "*");
    };
    window.addEventListener("message", hear);
    return () => {
      gone = true;
      window.removeEventListener("message", hear);
    };
  }, [view]);
  if (!view) return read.error ? <p className="muted">{read.error.refusal.message}</p> : null;
  return (
    <Section title={t("This repository's own view")}>
      <iframe ref={frame} className="custom-view" title={t("This repository's own view")} sandbox="allow-scripts" src="/frame.html" style={{ blockSize: height }} />
      <p className="small muted mono">{view.path}</p>
    </Section>
  );
}
