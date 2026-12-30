// Outside services that agents can use and that start workflows (FAC-19).
import { Unplug } from "lucide-react";
import { useState } from "react";
import { Link, useNavigate, useParams } from "react-router";
import { org, useAct, useRead } from "../../api/client";
import type { Connection, ConnectionTool, Ops, OutsideService } from "../../api/ops.gen";
import { fromServer, plural, rich, t } from "../../text";
import { Act, CheckField, Copyable, FormButton, Loaded, Notice, Page, PlaceAccess, Section, StatusMark, Tag, TextField, Time, longSecret } from "../../ui";
import { AreaPage } from "./AreaPage";
import { ServiceKey } from "./Keys";
import { ServiceNeed } from "./Stopped";

type One = Ops["connections.get"]["output"];
const text = (form: FormData, name: string): string => String(form.get(name) ?? "").trim();

function useCan(): boolean {
  const role = useRead("access.me", {}).data?.role;
  return role === "owner" || role === "admin";
}

/** What everyone who can use it can do with it, in the words of the form and the page. */
const insideHint = t("Agents may then tell it things from private places that all of these people can read. If not, an agent that read something private can tell it nothing.");

function Fields(p: { s: OutsideService; c?: Connection }) {
  const { s, c } = p;
  const keyHint = [s.key && fromServer(s.key), s.key_optional && t("Leave it empty if it asks for none.")].filter(Boolean).join(" ");
  const has_address = (s.own_address || !s.address) && s.id !== "email";
  return (
    <>
      {s.key && !c?.has_key && <TextField name="key" type="password" mono label={t("Key")} tell={keyHint} required={!s.key_optional} autoFocus />}
      {has_address && (
        <TextField name="address" type="url" mono label={t("Address")} {...(s.own_address ? { hint: fromServer(s.own_address) } : {})} defaultValue={c?.address ?? s.address ?? ""} required />
      )}
      {c?.has_key && has_address && <TextField name="key" type="password" mono label={t("Key")} tell={t("Only if you change the address. A key is sent nowhere but where it was given for.")} />}
      <TextField name="name" label={t("What to call it")} defaultValue={c?.name ?? s.name} maxLength={60} required />
    </>
  );
}

function Connect(p: { s: OutsideService; taken: string[] }) {
  const { s } = p;
  const go = useNavigate();
  const free = !p.taken.includes(s.id) && s.id !== "mcp" ? s.id : "";
  return (
    <FormButton
      op="connections.connect"
      label={t("Connect {name}", { name: s.name })}
      submit={t("Connect")}
      input={(form) => ({
        service: s.id,
        id: text(form, "id"),
        name: text(form, "name"),
        private: form.get("private") === "on",
        ...(text(form, "key") ? { key: text(form, "key") } : {}),
        ...(text(form, "address") ? { address: text(form, "address") } : {}),
      })}
      onDone={(c) => void go(`/agents/connections/${c.id}`)}
    >
      <Fields s={s} />
      <TextField name="id" mono label={t("Short name")} hint={t("Agents and workflows name it by this, such as @{name}. It cannot be changed.", { name: s.id })} defaultValue={free} pattern="[a-z0-9\-]{1,30}" required />
      <CheckField name="private" label={t("Only for people and agents I give access")} hint={t("If not, everyone in the organization can let their agents use it.")} />
      <p className="hint">{t("Agents can only read there to begin with. You choose on the next page what else they may do.")}</p>
    </FormButton>
  );
}

function Health(p: { c: Connection }) {
  if (p.c.trouble) return <StatusMark mark="failed" tone="bad">{t("Something is wrong")}</StatusMark>;
  return <StatusMark mark="done" tone="good">{t("Connected")}</StatusMark>;
}

export function Connections() {
  const read = useRead("connections.list", {});
  const services = useRead("connections.services", {});
  const can = useCan();
  const items = read.data?.items ?? [];
  return (
    <AreaPage at="/agents/connections">
      <Loaded
        read={read}
        empty={(x) =>
          x.items.length === 0 && (
            <Notice title={t("No service is connected")}>
              <p>{can ? t("Connect one below, and agents can read and work there, and what happens there can start workflows.") : t("Someone who manages the organization can connect services here.")}</p>
            </Notice>
          )
        }
      >
        {() => (
          <ul className="ready">
            {items.map((c) => (
              <li key={c.id}>
                <h2>
                  <Link to={`/agents/connections/${c.id}`}>
                    <bdi>{c.name}</bdi>
                  </Link>
                </h2>
                <Health c={c} />
                <p className="small muted">
                  <span className="mono">@{c.id}</span>{" "}
                  {plural(c.tools.filter((x) => x.allowed).length, { one: "{n} tool allowed", other: "{n} tools allowed" })}
                </p>
              </li>
            ))}
          </ul>
        )}
      </Loaded>
      {can && (
        <Section title={t("Connect a service")}>
          <Loaded read={services}>
            {(x) => (
              <ul className="ready">
                {x.items.map((s) => (
                  <li key={s.id}>
                    <h3>{fromServer(s.name)}</h3>
                    <p>{fromServer(s.about)}</p>
                    <Connect s={s} taken={items.map((c) => c.id)} />
                  </li>
                ))}
              </ul>
            )}
          </Loaded>
        </Section>
      )}
    </AreaPage>
  );
}

function ToolLine(p: { c: Connection; x: ConnectionTool; can: boolean }) {
  const { c, x } = p;
  const allow = useAct("connections.allow");
  // What an MCP server says of its tools is its own.
  const ours = c.service !== "mcp";
  const others = c.tools.filter((y) => y.allowed && y.name !== x.name).map((y) => y.name);
  return (
    <li>
      <label className="check-line">
        <input
          type="checkbox"
          checked={x.allowed}
          disabled={!p.can || allow.isPending}
          onChange={(e) => allow.mutate({ connection: c.id, tools: e.target.checked ? [...others, x.name] : others })}
        />
        <span className="mono">{x.name}</span>
        {x.changes && <Tag tone="wait">{t("Changes things there")}</Tag>}
      </label>
      <p className="small muted" {...(ours ? {} : { dir: "auto" })}>{ours ? fromServer(x.about) : x.about}</p>
      {x.differs && <p className="refusal">{t("The server describes this tool differently than when it was allowed. Read it again before you allow it.")}</p>}
    </li>
  );
}

function Listening(p: { x: One }) {
  const { connection: c, setup, hook, gives_secret, listens, examples, can_manage } = p.x;
  const [made, setMade] = useState("");
  const address = `${location.origin}/connections/${org()}/${c.id}`;
  if (!setup || !hook) return null;
  return (
    <Section title={t("What starts workflows")}>
      <p>
        {listens ? (
          c.heard_at != null ? (
            <>
              {t("It last said that something happened")} <Time at={c.heard_at} />.
            </>
          ) : (
            t("It has not said yet that anything happened there.")
          )
        ) : (
          t("What happens there does not start workflows yet.")
        )}
      </p>
      {can_manage && (
        <>
          <p>{fromServer(setup)}</p>
          <Copyable label={t("Address")} value={address} />
          {made && <Copyable label={t("Secret")} value={made} tell={t("Copy it now. It is not shown again.")} />}
          <div className="actions">
            {gives_secret ? (
              <FormButton op="connections.connect" label={listens ? t("Replace the secret") : t("Enter the secret")} submit={t("Save")} input={(form) => ({ connection: c.id, secret: text(form, "secret") })}>
                <TextField name="secret" type="password" mono label={t("Secret")} tell={t("It proves that what arrives comes from there. It is stored sealed and never shown again.")} required autoFocus />
              </FormButton>
            ) : (
              <NewSecret connection={c.id} again={listens} onMade={setMade} />
            )}
          </div>
        </>
      )}
      <p className="small muted">
        {t("In a workflow, choose the event connection.received at the place connection:{name}, only if event.data.kind is one of its own, such as:", { name: c.id })} <span className="mono">{examples.join(", ")}</span>
      </p>
    </Section>
  );
}
function NewSecret(p: { connection: string; again: boolean; onMade: (secret: string) => void }) {
  const connect = useAct("connections.connect");
  const make = () => {
    const secret = longSecret();
    connect.mutate({ connection: p.connection, secret }, { onSuccess: () => p.onMade(secret) });
  };
  return (
    <button type="button" className="button" disabled={connect.isPending} onClick={make}>
      {p.again ? t("Make another secret") : t("Make a secret")}
    </button>
  );
}

export function OneConnection() {
  const { id = "" } = useParams();
  const go = useNavigate();
  const read = useRead("connections.get", { connection: id });
  const services = useRead("connections.services", {}).data?.items ?? [];
  const x = read.data;
  const s = services.find((y) => y.id === x?.connection.service);
  return (
    <Page
      title={x?.connection.name ?? id}
      crumbs={[{ name: t("Connections"), to: "/agents/connections" }]}
      actions={
        x?.can_manage &&
        s && (
          <>
            <FormButton
              op="connections.connect"
              label={t("Edit")}
              submit={t("Save")}
              input={(form) => ({
                connection: id,
                name: text(form, "name"),
                inside: form.get("inside") === "on",
                ...(text(form, "key") ? { key: text(form, "key") } : {}),
                ...(text(form, "address") ? { address: text(form, "address") } : {}),
              })}
            >
              <Fields s={s} c={x.connection} />
              <CheckField name="inside" label={t("Only people with access to this connection can read what is in the service")} tell={insideHint} defaultChecked={x.connection.inside} />
            </FormButton>
            <Act op="connections.disconnect" input={{ connection: id }} label={t("Disconnect")} icon={Unplug} onDone={() => void go("/agents/connections")} />
          </>
        )
      }
    >
      <Loaded read={read}>
        {(x) => {
          const c = x.connection;
          return (
            <>
              <div className="at-work">
                <Health c={c} />
                <span className="mono small muted">@{c.id}</span>
                {c.address && <span className="mono small muted">{c.address}</span>}
              </div>
              {c.trouble && <p className="refusal">{c.trouble}</p>}
              {x.stops && (x.stops.without || x.stops.tasks > 0) && (
                <Section title={x.stops.without ? t("Agents go on without it") : plural(x.stops.tasks, { one: "{n} task waits for it", other: "{n} tasks wait for it" })}>
                  <p className="small muted">{x.stops.without ? t("They hear at once that it cannot be used, until it works again.") : rich("It began {when}. The work goes on by itself once agents can use it again.", { when: <Time key="when" at={x.stops.since} /> })}</p>
                  {!x.stops.without && <ServiceNeed connection={c.id} cause={x.stops.cause} />}
                </Section>
              )}
              {x.can_manage && c.has_key && <ServiceKey page={x} />}
              <Section title={t("What agents can do there")} actions={x.can_manage && c.service === "mcp" && <Act op="connections.find_tools" input={{ connection: c.id }} label={t("Look for tools again")} />}>
                {c.tools.length === 0 ? (
                  <p className="muted">{c.trouble ? t("Its tools are not known, because it did not answer.") : t("It is being asked which tools it has.")}</p>
                ) : (
                  <ul className="agents-memory">
                    {c.tools.map((y) => (
                      <ToolLine key={y.name} c={c} x={y} can={x.can_manage} />
                    ))}
                  </ul>
                )}
                <p className="small muted">{t("An agent also has to list a tool itself. What it reads there counts as coming from outside, so its workflow says what it may still do after that.")}</p>
              </Section>
              <Listening x={x} />
              <PlaceAccess place={`connection:${c.id}`} />
            </>
          );
        }}
      </Loaded>
    </Page>
  );
}
