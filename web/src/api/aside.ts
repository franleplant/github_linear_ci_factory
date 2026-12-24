// A browser opens at most six connections to one server over HTTP/1.1, for all its tabs together, and
// every open page holds one to stay current. From the seventh tab on nothing would load. That is how
// Plumbline is reached on one's own computer. Over HTTP/2 there is no such limit.

/** How long after someone looked away, so that going back and forth costs nothing. */
const LINGER = 5000;

const manyFit = (): boolean => {
  const [first] = performance.getEntriesByType("navigation") as PerformanceNavigationTiming[];
  return /^h[23]/.test(first?.nextHopProtocol ?? "");
};

/**
 * Calls `begin` when this page should be connected and `end` when it should not: while someone looks at
 * it, and otherwise in only one tab of all those with this `name` that nobody looks at, so that alerts
 * still arrive.
 */
export function whileNeeded(name: string, begin: () => void, end: () => void): () => void {
  // Browsers offer locks between tabs only to addresses that they hold to be safe.
  if (manyFit() || !("locks" in navigator)) {
    begin();
    return end;
  }
  let connected = false;
  const set = (on: boolean) => {
    if (on === connected) return;
    connected = on;
    if (on) begin();
    else end();
  };
  let leaving: ReturnType<typeof setTimeout> | undefined;
  let waiting: AbortController | undefined;
  /** Lets another tab be the one. */
  let release: (() => void) | undefined;
  const look = () => {
    clearTimeout(leaving);
    if (document.visibilityState === "visible") {
      set(true);
      waiting?.abort();
      waiting = undefined;
      release?.();
      release = undefined;
      return;
    }
    leaving = setTimeout(() => release === undefined && set(false), LINGER);
    if (waiting) return;
    const mine = new AbortController();
    waiting = mine;
    const hold = () =>
      new Promise<void>((done) => {
        if (mine.signal.aborted) return done();
        release = done;
        set(true);
      });
    // It ends with an error when it is no longer wanted, which is as it should be.
    navigator.locks.request(name, { signal: mine.signal }, hold).catch(() => undefined);
  };
  look();
  document.addEventListener("visibilitychange", look);
  return () => {
    document.removeEventListener("visibilitychange", look);
    clearTimeout(leaving);
    waiting?.abort();
    release?.();
    set(false);
  };
}
