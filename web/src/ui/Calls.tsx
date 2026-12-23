// "Show me the call" (MCP-4). Lists what the page on screen reads and the actions it offers, each
// as a request an agent, a terminal, or a program can make. It works from what the page uses, so
// areas get it without doing anything.
import { useState } from "react";
import { type Call, org, useCalls } from "../api/client";
import { asCommand, asHttp, asMcp } from "../api/command";
import { ops } from "../api/ops.gen";
import { Dialog } from "./index";
import "./calls.css";

const ways = {
  MCP: (c: Call) => asMcp(c.op, c.input),
  "Command line": (c: Call) => asCommand(c.op, ops[c.op].fields, c.input),
  API: (c: Call) => asHttp(c.op, org(), c.input),
};
type Way = keyof typeof ways;

function One(p: { call: Call; way: Way }) {
  const [copied, setCopied] = useState(false);
  const text = ways[p.way](p.call);
  const copy = async () => {
    await navigator.clipboard.writeText(text);
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };
  return (
    <li>
      <div>
        <strong>{ops[p.call.op].title}</strong>
        <button type="button" className="button quiet" aria-label={`Copy ${ops[p.call.op].title}`} onClick={() => void copy()}>
          {copied ? "Copied" : "Copy"}
        </button>
      </div>
      <pre className="mono">{text}</pre>
    </li>
  );
}

function List() {
  const { reads, acts } = useCalls();
  const [way, setWay] = useState<Way>("MCP");
  const part = (name: string, calls: Call[]) =>
    calls.length > 0 && (
      <section>
        <h2>{name}</h2>
        <ul>
          {calls.map((c) => (
            <One key={`${c.op} ${JSON.stringify(c.input)}`} call={c} way={way} />
          ))}
        </ul>
      </section>
    );
  return (
    <div className="calls">
      <div className="top">
        <h1>The same through MCP or a terminal</h1>
        <div role="group" aria-label="Show as">
          {(Object.keys(ways) as Way[]).map((w) => (
            <button key={w} type="button" className="button" aria-pressed={w === way} onClick={() => setWay(w)}>
              {w}
            </button>
          ))}
        </div>
      </div>
      {part("What this page shows", reads)}
      {part("What you can do here", acts)}
    </div>
  );
}

export function Calls() {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button type="button" className="button quiet" onClick={() => setOpen(true)}>
        Show the calls
      </button>
      <Dialog open={open} label="The same through MCP or a terminal" onClose={() => setOpen(false)}>
        <List />
      </Dialog>
    </>
  );
}
