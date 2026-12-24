// A terminal on a machine (CI-17). Everyone who opens it sees the same one.
import { FitAddon } from "@xterm/addon-fit";
import { type ITheme, Terminal as Screen } from "@xterm/xterm";
import "@xterm/xterm/css/xterm.css";
import { useEffect, useRef, useState } from "react";
import { openTerminal } from "../../api/client";
import { t } from "../../text";
import { usePrefs } from "../../ui/prefs";

/** The page's own colors, as numbers, which is all that a terminal understands. */
function colors(at: HTMLElement): ITheme {
  const probe = document.createElement("i");
  at.append(probe);
  const get = (name: string) => {
    probe.style.color = `var(--${name})`;
    return getComputedStyle(probe).color;
  };
  const [text, muted, bad, good, warn, chalk] = [get("text"), get("muted"), get("bad"), get("good"), get("warn"), get("chalk")];
  const theme: ITheme = {
    background: get("surface"),
    foreground: text,
    cursor: chalk,
    cursorAccent: get("surface"),
    selectionBackground: get("chalk-soft"),
    ...{ black: get("sunk"), red: bad, green: good, yellow: warn, blue: chalk, magenta: chalk, cyan: chalk, white: text },
    ...{ brightBlack: muted, brightRed: bad, brightGreen: good, brightYellow: warn, brightBlue: chalk, brightMagenta: chalk, brightCyan: chalk, brightWhite: text },
  };
  probe.remove();
  return theme;
}

export default function Terminal(p: { id: string; name: string; /** Nobody else gets into it. */ alone?: boolean }) {
  const at = useRef<HTMLDivElement>(null);
  const after = useRef<HTMLParagraphElement>(null);
  const screen = useRef<Screen>(null);
  const [state, setState] = useState<"connecting" | "connected" | "away">("connecting");
  const { theme } = usePrefs();

  useEffect(() => {
    const box = at.current;
    if (!box) return;
    const style = getComputedStyle(box);
    const s = new Screen({
      fontFamily: style.fontFamily,
      fontSize: Number.parseFloat(style.fontSize),
      lineHeight: 1.25,
      theme: colors(box),
      minimumContrastRatio: 4.5,
      screenReaderMode: true,
      cursorBlink: !matchMedia("(prefers-reduced-motion: reduce)").matches,
    });
    const fit = new FitAddon();
    s.loadAddon(fit);
    s.open(box);
    s.textarea?.setAttribute("aria-label", t("Terminal of {step}", { step: p.name }));
    // A terminal takes every key, so there has to be one that leads out of it.
    s.attachCustomKeyEventHandler((e) => {
      if (e.key !== "F6") return true;
      if (e.type === "keydown") {
        e.preventDefault();
        after.current?.focus();
      }
      return false;
    });
    screen.current = s;

    let socket: WebSocket | undefined;
    let again: ReturnType<typeof setTimeout> | undefined;
    let pause = 500;
    const send = (what: string | Uint8Array<ArrayBuffer>) => socket?.readyState === WebSocket.OPEN && socket.send(what);
    const resize = () => {
      fit.fit();
      send(JSON.stringify({ columns: s.cols, rows: s.rows }));
    };
    const connect = () => {
      const mine = openTerminal(p.id);
      socket = mine;
      mine.onopen = () => {
        // What was shown before comes again.
        s.reset();
        pause = 500;
        setState("connected");
        resize();
      };
      mine.onmessage = (m) => m.data instanceof ArrayBuffer && s.write(new Uint8Array(m.data));
      mine.onclose = () => {
        setState("away");
        again = setTimeout(connect, pause);
        pause = Math.min(pause * 2, 10_000);
      };
    };
    const encoder = new TextEncoder();
    s.onData((d) => send(encoder.encode(d)));
    s.onBinary((d) => send(Uint8Array.from(d, (c) => c.charCodeAt(0))));
    connect();
    const watch = new ResizeObserver(resize);
    watch.observe(box);
    // Its letters are measured, so they have to be there.
    void document.fonts.load(`${style.fontSize} ${style.fontFamily}`).then(resize);
    s.focus();
    return () => {
      clearTimeout(again);
      watch.disconnect();
      if (socket) socket.onclose = null;
      socket?.close();
      s.dispose();
    };
  }, [p.id, p.name]);

  useEffect(() => {
    const paint = () => {
      if (screen.current && at.current) screen.current.options.theme = colors(at.current);
    };
    paint();
    const dark = matchMedia("(prefers-color-scheme: dark)");
    dark.addEventListener("change", paint);
    return () => dark.removeEventListener("change", paint);
  }, [theme]);

  return (
    <div className="terminal-frame" data-state={state}>
      <div className="terminal-screen mono" ref={at} />
      <p ref={after} tabIndex={-1} className="muted small" role="status">
        {state === "connected" ? p.alone ? t("Press F6 to leave the terminal with the keyboard.") : t("Everyone who opens this page uses the same terminal. Press F6 to leave it with the keyboard.") : state === "connecting" ? t("Connecting to the machine.") : t("The connection was lost. Trying again.")}
      </p>
    </div>
  );
}
