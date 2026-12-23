// Where a person confirms what an agent or a program may not do alone (MCP-3). Whoever asked gives
// them the link. What is asked is after the `#`, so only this page reads it.
import { useState } from "react";
import { useLocation, useParams } from "react-router";
import { titleOf } from "../api/client";
import { type OpName, type Ops, ops } from "../api/ops.gen";
import { t } from "../text";
import { Act, Facts, Notice, Page } from "../ui";

type Asked = { input: Record<string, unknown>; key: string | null };

function read(hash: string): Asked | null {
  try {
    const bytes = Uint8Array.from(atob(hash.slice(1).replaceAll("-", "+").replaceAll("_", "/")), (c) => c.charCodeAt(0));
    const asked = JSON.parse(new TextDecoder().decode(bytes)) as Asked;
    return typeof asked.input === "object" && asked.input !== null ? asked : null;
  } catch {
    return null;
  }
}

/** `single_sign_on` as people read it. */
const nameOf = (field: string): string => {
  const words = field.replaceAll("_", " ");
  return words.charAt(0).toUpperCase() + words.slice(1);
};
const written = (value: unknown): string => (typeof value === "string" ? value : JSON.stringify(value, null, 2));

export function Confirm() {
  const { op = "" } = useParams();
  const { hash } = useLocation();
  const [done, setDone] = useState(false);
  const asked = read(hash);
  if (!(op in ops) || !asked || ops[op as OpName].query)
    return (
      <Page title={t("Confirm a request")}>
        <Notice title={t("This link is not complete")}>
          <p>{t("Part of it is missing, or it was made for another version. Ask whoever gave it to you for a new one.")}</p>
        </Notice>
      </Page>
    );
  const name = op as OpName;
  const facts = Object.entries(asked.input).filter(([, value]) => value !== null);
  return (
    <Page title={titleOf(name)}>
      {done ? (
        <Notice title={t("Done")}>
          <p>{t("Whoever asked can go on. You can close this page.")}</p>
        </Notice>
      ) : (
        <div className="confirm">
          <p>{t("An agent or a program asks for this and may not do it without you.")}</p>
          <p>{t(ops[name].about)}</p>
          {facts.length > 0 && <Facts facts={facts.map(([field, value]) => [nameOf(field), <bdi key={field}>{written(value)}</bdi>])} />}
          <p className="muted">{t("Go on only if you know who asks and why. If you do not, close this page, and nothing happens.")}</p>
          <Act op={name} input={asked.input as Ops[OpName]["input"]} {...(asked.key ? { asKey: asked.key } : {})} primary onDone={() => setDone(true)} />
        </div>
      )}
    </Page>
  );
}
