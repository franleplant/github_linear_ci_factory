// Where agents get the models they think with (FAC-2).
import { Plug } from "lucide-react";
import { useState } from "react";
import { useRead, useStart } from "../../api/client";
import type { Model, Ops } from "../../api/ops.gen";
import { number, t } from "../../text";
import { Act, By, FormButton, Loaded, Notice, StatusMark, TextField, Time, toast } from "../../ui";
import { AreaPage } from "./Agents";
import { dollars } from "./parts";

type Provider = Ops["providers.list"]["output"]["items"][number];

const cost = (n: number | null | undefined) => dollars((n ?? 0) * 1e6);

function ModelTable(p: { models: Model[] }) {
  return (
    <div className="scroll" role="region" aria-label={t("Its models")} tabIndex={0}>
      <table className="models">
        <thead>
          <tr>
            <th>{t("Model")}</th>
            <th>{t("Takes in")}</th>
            <th>{t("Writes")}</th>
            <th>{t("A million tokens in")}</th>
            <th>{t("A million tokens out")}</th>
          </tr>
        </thead>
        <tbody>
          {p.models.map((m) => (
            <tr key={m.name}>
              <td>
                <bdi>{m.title || m.name}</bdi> <span className="mono small muted">{m.name}</span>
              </td>
              <td className="tabular">{number(m.context)}</td>
              <td className="tabular">{number(m.output)}</td>
              <td className="tabular">{cost(m.costs?.input)}</td>
              <td className="tabular">{cost(m.costs?.output)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

/** Asks it one question right after connecting, so that a wrong key shows here and not in an agent's work. */
function useTry() {
  const start = useStart();
  return (x: Provider) => void start("providers.try", { provider: x.id }).catch((e: Error) => toast({ text: e.message, problem: true }));
}

const keyHint = t("Make one in the Claude Console, at platform.claude.com, under API keys. It is stored sealed, sent only to the Claude API, and never shown again.");

function ConnectClaude(p: { primary?: boolean; provider?: Provider }) {
  const tryIt = useTry();
  return (
    <FormButton
      op="providers.connect"
      label={p.provider ? t("Replace the key") : t("Connect Claude")}
      submit={p.provider ? t("Save") : t("Connect")}
      {...(p.primary ? { primary: true } : {})}
      onDone={tryIt}
      input={(form) => ({ kind: "anthropic", key: String(form.get("key")), ...(p.provider ? { provider: p.provider.id } : {}) })}
    >
      <TextField name="key" type="password" label={t("API key")} hint={keyHint} required autoFocus mono />
    </FormButton>
  );
}

/** A model of your own, or of another company, behind the chat completions protocol. */
function ConnectOther(p: { provider?: Provider }) {
  const m = p.provider?.models[0];
  const tryIt = useTry();
  const [paid, setPaid] = useState(Boolean(m?.costs?.input || m?.costs?.output));
  return (
    <FormButton
      op="providers.connect"
      label={p.provider ? t("Edit") : t("Connect another model")}
      submit={p.provider ? t("Save") : t("Connect")}
      onDone={tryIt}
      input={(form) => {
        const n = (name: string) => Number(form.get(name) || 0);
        const key = String(form.get("key") ?? "").trim();
        const model: Model = {
          name: String(form.get("model")),
          title: String(form.get("title") ?? ""),
          context: n("context"),
          output: n("output"),
          costs: { input: n("input"), output: n("written") },
          sees: form.get("sees") !== null,
        };
        const others = p.provider?.models.slice(1) ?? [];
        return {
          kind: "compatible",
          name: String(form.get("name")),
          address: String(form.get("address")),
          models: [model, ...others],
          ...(key ? { key } : {}),
          ...(p.provider ? { provider: p.provider.id } : {}),
        };
      }}
    >
      <TextField name="name" label={t("What to call it")} required autoFocus defaultValue={p.provider?.name ?? ""} maxLength={60} />
      <TextField name="address" label={t("Address")} type="url" required mono defaultValue={p.provider?.address ?? ""} hint={t("Where it speaks the chat completions protocol. It usually ends in /v1.")} />
      <TextField name="key" label={t("API key")} type="password" mono hint={p.provider?.has_key ? t("Leave it empty to keep the one there is.") : t("Leave it empty if your service asks for none.")} />
      <div className="agents-side-by-side">
        <TextField name="model" label={t("Model, as the service calls it")} required mono defaultValue={m?.name ?? ""} />
        <TextField name="title" label={t("Its name for people")} defaultValue={m?.title ?? ""} />
      </div>
      <div className="agents-side-by-side">
        <TextField name="context" label={t("Tokens it can take in")} type="number" required defaultValue={String(m?.context ?? 128_000)} />
        <TextField name="output" label={t("Tokens it can write")} type="number" required defaultValue={String(m?.output ?? 8_000)} />
      </div>
      <label className="check-line">
        <input type="checkbox" name="sees" defaultChecked={m?.sees ?? false} />
        <span>{t("It can look at pictures")}</span>
      </label>
      <label className="check-line">
        <input type="checkbox" checked={paid} onChange={(e) => setPaid(e.target.checked)} />
        <span>{t("It costs money for each token")}</span>
      </label>
      {paid && (
        <div className="agents-side-by-side">
          <TextField name="input" label={t("Dollars for a million tokens in")} required defaultValue={String(m?.costs?.input ?? "")} />
          <TextField name="written" label={t("Dollars for a million tokens out")} required defaultValue={String(m?.costs?.output ?? "")} />
        </div>
      )}
    </FormButton>
  );
}

/** Whether it answers, as far as anyone knows. */
function Standing(p: { provider: Provider }) {
  const { trouble, tried } = p.provider;
  if (tried?.state === "asked") return <StatusMark mark="half" tone="active">{t("Trying it")}</StatusMark>;
  if (trouble) return <StatusMark mark="failed" tone="bad">{t("Did not answer the last time")}</StatusMark>;
  return <StatusMark mark="done" tone="good">{tried ? t("Works") : t("Connected")}</StatusMark>;
}

export function Models() {
  const read = useRead("providers.list", {});
  const me = useRead("access.me", {}).data;
  const can = me?.role === "owner" || me?.role === "admin";
  return (
    <AreaPage at="/agents/models" actions={can && read.data && read.data.items.length > 0 && <><ConnectOther /><ConnectClaude /></>}>
      <Loaded
        read={read}
        empty={(x) =>
          x.items.length === 0 && (
            <Notice title={t("No model is connected")} icon={Plug}>
              <p>{t("Agents think with a model from a provider you choose, under your own account there. Everything else in Plumbline works without one.")}</p>
              {can ? (
                <div className="actions">
                  <ConnectClaude primary />
                  <ConnectOther />
                </div>
              ) : (
                <p>{t("Someone who manages the organization can connect one here.")}</p>
              )}
            </Notice>
          )
        }
      >
        {(x) =>
          x.items.map((p, n) => (
            <section key={p.id} className="provider" aria-label={t("Provider {name}", { name: p.name })}>
              <header>
                <h2>
                  <bdi>{p.name}</bdi>
                </h2>
                <Standing provider={p} />
                {can && (
                  <div className="actions">
                    {p.tried?.state !== "asked" && <Act op="providers.try" input={{ provider: p.id }} label={t("Try it")} />}
                    {p.kind === "anthropic" ? <ConnectClaude provider={p} /> : <ConnectOther provider={p} />}
                    <Act op="providers.disconnect" input={{ provider: p.id }} label={t("Disconnect")} />
                  </div>
                )}
              </header>
              {p.trouble && <p className="refusal">{p.trouble}</p>}
              <p className="small muted">
                <span className="mono">{p.address}</span> · {t("connected by")} <By of={p.connected_by} />
              </p>
              {p.tried && p.tried.state !== "asked" && (
                <p className="small muted">
                  {t("Last tried with {model}, for {cost}", { model: p.tried.model, cost: dollars(p.tried.cost) })} · <Time at={p.tried.at} />
                </p>
              )}
              {x.items.length > 1 && n === 0 && <p className="small muted">{t("Agents that name no model use the first one here.")}</p>}
              <ModelTable models={p.models} />
              <p className="small muted">{t("This provider receives everything that agents using its models read and write.")}</p>
            </section>
          ))
        }
      </Loaded>
    </AreaPage>
  );
}
