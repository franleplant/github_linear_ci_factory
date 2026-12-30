// The keys of connected services and model providers: when they end, who needs them, and a new one (FAC-2, FAC-19).
import type { ReactNode } from "react";
import { useRead } from "../../api/client";
import type { AboutKey, NeedAction, Ops } from "../../api/ops.gen";
import { dayAt, fromServer, plural, rich, shortDate, t } from "../../text";
import { Act, FormButton, Section, TextField, Time, Who, toast } from "../../ui";
import { useTry } from "./Models";

type Provider = Ops["providers.list"]["output"]["items"][number];

/** The start of the day that was given, where the viewer is. */
const endOf = (form: FormData): number => {
  const day = String(form.get("ends") ?? "");
  return day ? new Date(`${day}T00:00:00`).getTime() : 0;
};
const End = (p: { ends?: number | null | undefined; autoFocus?: boolean }) => (
  <TextField name="ends" type="date" label={t("Runs out on")} tell={t("You hear of it some days before. Leave it empty if you do not know, or if it does not run out.")} defaultValue={p.ends ? dayAt(p.ends) : ""} autoFocus={p.autoFocus ?? false} />
);
const key = (form: FormData) => String(form.get("key") ?? "").trim();
/** Until a new one was let in, the one before stays. */
const safe = (about: AboutKey | null | undefined) => about?.untried && toast({ text: t("The new key is used from now on. If it is refused, the one before is used again.") });

export function NewServiceKey(p: { connection: string; primary?: boolean; label: string }) {
  const c = useRead("connections.get", { connection: p.connection }).data?.connection;
  const s = useRead("connections.services", {}).data?.items.find((x) => x.id === c?.service);
  return (
    <FormButton
      op="connections.connect"
      label={p.label}
      submit={t("Save")}
      {...(p.primary ? { primary: true } : {})}
      input={(form) => ({ connection: p.connection, key: key(form), ...(s?.tells_end ? {} : { key_ends: endOf(form) }) })}
      onDone={(x) => safe(x.about_key)}
    >
      <TextField name="key" type="password" mono label={t("Key")} {...(s?.key ? { hint: fromServer(s.key) } : {})} required autoFocus />
      {s && !s.tells_end && <End />}
    </FormButton>
  );
}
export function NewProviderKey(p: { provider: Pick<Provider, "id" | "kind">; primary?: boolean; label: string; hint?: ReactNode }) {
  const tryIt = useTry();
  return (
    <FormButton
      op="providers.connect"
      label={p.label}
      submit={t("Save")}
      {...(p.primary ? { primary: true } : {})}
      input={(form) => ({ kind: p.provider.kind, provider: p.provider.id, key: key(form), key_ends: endOf(form) })}
      onDone={(x) => {
        safe(x.about_key);
        tryIt(x);
      }}
    >
      <TextField name="key" type="password" mono label={t("Key")} {...(p.hint ? { tell: p.hint } : {})} required autoFocus />
      <End />
    </FormButton>
  );
}

function Key(p: { about: AboutKey | null | undefined; agents: string[] | null | undefined; children: ReactNode }) {
  const { about: a, agents } = p;
  const ended = a?.ends != null && a.ends <= Date.now();
  const note = [
    a?.refused != null ? t("The new one was refused") : a?.untried ? t("The new one was not used yet") : undefined,
    a?.ends != null && (ended ? t("Should have run out {when}", { when: shortDate(a.ends) }) : t("Runs out {when}", { when: shortDate(a.ends) })),
    agents && plural(agents.length, { one: "{n} agent needs it", other: "{n} agents need it" }),
  ].filter(Boolean);
  return (
    <Section title={t("Key")} folded note={note.join(" · ")} actions={p.children}>
      {a?.refused != null && <p>{rich("A new one was refused {when}, so the one before is used again.", { when: <Time key="when" at={a.refused} /> })}</p>}
      {a?.untried && <p>{t("If the new one is refused, the one before is used again.")}</p>}
      {a?.ends == null && <p className="small muted">{t("Nobody said when it runs out.")}</p>}
      {Boolean(a?.since) && <p className="small muted">{rich("Entered {when}", { when: <Time key="when" at={a?.since ?? 0} /> })}</p>}
      {agents && agents.length > 0 && (
        <p className="at-work">
          {agents.map((m) => (
            <Who key={m} id={m} />
          ))}
        </p>
      )}
    </Section>
  );
}
/** The key of a connection, for those who manage it. */
export function ServiceKey(p: { page: Ops["connections.get"]["output"] }) {
  const { connection: c, used_by } = p.page;
  const s = useRead("connections.services", {}).data?.items.find((x) => x.id === c.service);
  return (
    <Key about={c.about_key} agents={used_by}>
      <NewServiceKey connection={c.id} label={t("Replace the key")} />
      {s && !s.tells_end && (
        <FormButton op="connections.connect" label={t("Say when it runs out")} submit={t("Save")} input={(form) => ({ connection: c.id, key_ends: endOf(form) })}>
          <End ends={c.about_key?.ends} autoFocus />
        </FormButton>
      )}
    </Key>
  );
}
/** The key of a model provider, for those who manage the organization. */
export function ProviderKey(p: { provider: Provider; hint?: ReactNode }) {
  const { provider } = p;
  const agents = useRead("providers.used_by", { provider: provider.id }).data?.agents;
  return (
    <Key about={provider.about_key} agents={agents}>
      <NewProviderKey provider={provider} label={t("Replace the key")} hint={p.hint} />
      <FormButton op="providers.connect" label={t("Say when it runs out")} submit={t("Save")} input={(form) => ({ kind: provider.kind, provider: provider.id, key_ends: endOf(form) })}>
        <End ends={provider.about_key?.ends} autoFocus />
      </FormButton>
    </Key>
  );
}

/** A key that ends soon, or a new one that was refused, in the inbox. */
export function KeyNeed(p: { actions: NeedAction[]; children?: ReactNode }) {
  const [enter, keep] = p.actions;
  if (!enter) return null;
  const which = enter.input as { connection?: string; provider?: string; kind?: Provider["kind"] };
  const label = t("Enter a new key");
  return (
    <div className="actions">
      {which.connection && <NewServiceKey connection={which.connection} label={label} primary />}
      {which.provider && which.kind && <NewProviderKey provider={{ id: which.provider, kind: which.kind }} label={label} primary />}
      {keep && <Act op={keep.op as "connections.connect"} input={keep.input as Ops["connections.connect"]["input"]} label={t("Keep the one before")} done={t("The one before stays.")} />}
      {p.children}
    </div>
  );
}
