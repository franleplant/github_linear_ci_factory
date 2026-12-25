import { Check, Copy } from "lucide-react";
import { useState } from "react";
import { asMcp, org, titleOf, useReadsOnScreen } from "../api/client";
import { asCommand, asHttp } from "../api/command";
import { type OpName, ops } from "../api/ops.gen";
import { languages, t } from "../text";
import { Dialog, Keys } from "../ui";
import { useCommands } from "../ui/commands";
import { type Prefs, setPrefs, usePrefs } from "../ui/prefs";

type Open = { open: boolean; onClose: () => void };

/** Every key that does something on this page. */
export function Shortcuts(p: Open) {
  const commands = useCommands();
  const { letterKeys } = usePrefs();
  const shown = new Map(commands.filter((c) => c.keys).map((c) => [c.keys ?? "", c.name]));
  if (!shown.has("j")) shown.set("j", t("Next in the list"));
  if (!shown.has("k")) shown.set("k", t("Previous in the list"));
  return (
    <Dialog open={p.open} label={t("Keyboard shortcuts")} onClose={p.onClose}>
      <div className="dialog-body">
        <dl className="shortcuts">
          {[...shown].map(([keys, name]) => (
            <div key={keys} data-off={!letterKeys && !keys.startsWith("mod")}>
              <dt>{name}</dt>
              <dd>
                <Keys keys={keys} />
              </dd>
            </div>
          ))}
        </dl>
        <label className="check">
          <input type="checkbox" checked={letterKeys} onChange={(e) => setPrefs({ letterKeys: e.target.checked })} />
          <span>{t("Use shortcuts of a single letter")}</span>
          <span className="hint">{t("Turn this off if they get in the way of speech input.")}</span>
        </label>
      </div>
    </Dialog>
  );
}

const themes = (): [Prefs["theme"], string][] => [
  ["system", t("As this device")],
  ["light", t("Light")],
  ["dark", t("Dark")],
];

export function Appearance(p: Open) {
  const now = usePrefs();
  return (
    <Dialog open={p.open} label={t("Appearance and language")} onClose={p.onClose}>
      <div className="dialog-body">
        <fieldset className="choices">
          <legend>{t("Theme")}</legend>
          {themes().map(([value, name]) => (
            <label key={value}>
              <input type="radio" name="theme" checked={now.theme === value} onChange={() => setPrefs({ theme: value })} />
              {name}
            </label>
          ))}
        </fieldset>
        <div className="field">
          <label htmlFor="language">{t("Language")}</label>
          <select id="language" value={now.language} onChange={(e) => setPrefs({ language: e.target.value })}>
            {languages().map((l) => (
              <option key={l} value={l} lang={l}>
                {new Intl.DisplayNames([l], { type: "language" }).of(l)}
              </option>
            ))}
          </select>
        </div>
        <label className="check">
          <input type="checkbox" checked={now.full} onChange={(e) => setPrefs({ full: e.target.checked, details: e.target.checked })} />
          <span>{t("Show everything right away")}</span>
          <span className="hint">{t("Pages show what they are about, and keep the rest one click away. With this, all of it is open from the start.")}</span>
        </label>
        <p className="hint">{t("These are kept in this browser.")}</p>
      </div>
    </Dialog>
  );
}

type Request = { op: OpName; input: unknown };
/** The ways to ask for the same. */
const ways = {
  mcp: { name: "MCP", write: (r: Request) => asMcp(r.op, r.input) },
  command: { name: () => t("Command line"), write: (r: Request) => asCommand(r.op, ops[r.op].fields, r.input as object) },
  api: { name: "API", write: (r: Request) => asHttp(r.op, org(), r.input as object) },
};
type Way = keyof typeof ways;

function CopyRequest(p: { request: Request; way: Way }) {
  const [copied, setCopied] = useState(false);
  const text = ways[p.way].write(p.request);
  const title = titleOf(p.request.op);
  return (
    <li>
      <div>
        <strong>{title}</strong>
        <button
          type="button"
          className="button"
          onClick={() => {
            void navigator.clipboard.writeText(text);
            setCopied(true);
            setTimeout(() => setCopied(false), 1500);
          }}
        >
          {copied ? <Check aria-hidden="true" /> : <Copy aria-hidden="true" />}
          {copied ? t("Copied") : t("Copy request")}
          <span className="unseen">{title}</span>
        </button>
      </div>
      <pre className="mono" dir="ltr" tabIndex={0}>
        {text}
      </pre>
    </li>
  );
}

/** The requests for everything on this page: over MCP, in a terminal, and over the API (MCP-4). */
export function ForAgents(p: Open) {
  return (
    <Dialog open={p.open} label={t("This page for an agent")} onClose={p.onClose} wide>
      <Requests />
    </Dialog>
  );
}
function Requests() {
  const [way, setWay] = useState<Way>("mcp");
  const reads = useReadsOnScreen();
  const actions = useCommands().flatMap((c) => (c.request ? [c.request] : []));
  // The same action can be offered twice on a page.
  const once = (all: Request[]) => [...new Map(all.map((r) => [r.op + JSON.stringify(r.input), r]))];
  const lists: [string, [string, Request][]][] = [
    [t("What it shows"), once(reads)],
    [t("What can be done"), once(actions)],
  ];
  return (
    <div className="dialog-body">
      <p>{t("An agent or a program can read and do all of this, with its own permissions. Copy a request to see how.")}</p>
      <fieldset className="choices">
        <legend>{t("Show as")}</legend>
        {(Object.keys(ways) as Way[]).map((w) => {
          const { name } = ways[w];
          return (
            <label key={w}>
              <input type="radio" name="way" checked={w === way} onChange={() => setWay(w)} />
              {typeof name === "string" ? name : name()}
            </label>
          );
        })}
      </fieldset>
      {lists.map(
        ([title, requests]) =>
          requests.length > 0 && (
            <section key={title}>
              <h3>{title}</h3>
              <ul className="requests">
                {requests.map(([key, r]) => (
                  <CopyRequest key={key} request={r} way={way} />
                ))}
              </ul>
            </section>
          ),
      )}
    </div>
  );
}
