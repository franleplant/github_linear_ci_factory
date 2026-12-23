import { Check, Copy } from "lucide-react";
import { useState } from "react";
import { asMcp, titleOf, useReadsOnScreen } from "../api/client";
import type { OpName } from "../api/ops.gen";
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
  shown.set("j", t("Next in the list"));
  shown.set("k", t("Previous in the list"));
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
        <p className="hint">{t("These are kept in this browser.")}</p>
      </div>
    </Dialog>
  );
}

function CopyRequest(p: { op: OpName; input: unknown }) {
  const [copied, setCopied] = useState(false);
  return (
    <li>
      <div>
        <strong>{titleOf(p.op)}</strong>
        <code className="mono muted">{p.op.replaceAll(".", "_")}</code>
      </div>
      <button
        type="button"
        className="button"
        onClick={() => {
          void navigator.clipboard.writeText(asMcp(p.op, p.input));
          setCopied(true);
          setTimeout(() => setCopied(false), 1500);
        }}
      >
        {copied ? <Check aria-hidden="true" /> : <Copy aria-hidden="true" />}
        {copied ? t("Copied") : t("Copy request")}
        <span className="unseen">{titleOf(p.op)}</span>
      </button>
    </li>
  );
}

/** The MCP requests for everything on this page (MCP-4). */
export function ForAgents(p: Open) {
  return (
    <Dialog open={p.open} label={t("This page for an agent")} onClose={p.onClose} wide>
      <Requests />
    </Dialog>
  );
}
function Requests() {
  const reads = useReadsOnScreen();
  const actions = useCommands().flatMap((c) => (c.request ? [c.request] : []));
  const lists: [string, { op: OpName; input: unknown }[]][] = [
    [t("What it shows"), reads],
    [t("What can be done"), actions],
  ];
  return (
    <div className="dialog-body">
      <p>{t("An agent can read and do all of this through MCP, with its own permissions. Copy a request to see how.")}</p>
      {lists.map(
        ([title, requests]) =>
          requests.length > 0 && (
            <section key={title}>
              <h3>{title}</h3>
              <ul className="requests">
                {requests.map((r) => (
                  <CopyRequest key={r.op + JSON.stringify(r.input)} op={r.op} input={r.input} />
                ))}
              </ul>
            </section>
          ),
      )}
    </div>
  );
}
