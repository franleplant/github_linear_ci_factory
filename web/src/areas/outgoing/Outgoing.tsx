// Other services that are told what happens, and what became of each request (MCP-16).
import { Pencil, Plus, Send } from "lucide-react";
import { type ReactNode, useState } from "react";
import { Route, Routes, useNavigate, useParams } from "react-router";
import { useAll, useRead } from "../../api/client";
import { type AddressView, type Attempt, type Delivery, events } from "../../api/ops.gen";
import { list, plural, t } from "../../text";
import { Act, By, Facts, FormButton, Loaded, More, Notice, ObjectPage, Page, Reference, Row, Rows, Section, SelectField, Side, Tabs, TextField, Time } from "../../ui";
import { AddressState, DeliveryState } from "./state";
import "./outgoing.css";

const ORG = "org";
const words = (form: FormData, name: string): string[] => String(form.get(name) ?? "").split(/[\s,]+/).filter(Boolean);
const said = (kind: string): string => (kind === "outgoing.test" ? t("A test.") : t(events[kind] ?? kind));

/** An answer is on its way, or another attempt is close. */
const sending = (d: Delivery): boolean => d.state === "waiting" && d.failures < 3;

function AddressFields(p: { address?: AddressView }) {
  const a = p.address;
  return (
    <>
      <TextField name="name" label={t("Name")} required autoFocus maxLength={100} {...(a ? { defaultValue: a.name } : {})} />
      <TextField name="url" label={t("Web address")} hint={t("Where the requests go, such as https://example.com/plumbline.")} type="url" mono required {...(a ? { defaultValue: a.url } : {})} />
      <TextField
        name="kinds"
        label={t("Only these events")}
        hint={t("Such as ticket.closed, or ticket. for everything about tickets. Leave it empty to send everything.")}
        mono
        {...(a ? { defaultValue: a.kinds.join(" ") } : {})}
      />
    </>
  );
}

function NewAddress() {
  const go = useNavigate();
  const teams = useAll("access.teams", {});
  return (
    <FormButton
      op="outgoing.create"
      primary
      icon={<Plus aria-hidden="true" />}
      submit={t("Add address")}
      input={(form) => {
        const place = String(form.get("place"));
        return { name: String(form.get("name")), url: String(form.get("url")), kinds: words(form, "kinds"), ...(place === ORG ? {} : { place }) };
      }}
      onDone={(a) => void go(`/outgoing/${a.id}`)}
    >
      <AddressFields />
      <SelectField
        name="place"
        label={t("From where")}
        hint={t("It is sent only what you can see yourself.")}
        options={[{ value: ORG, name: t("The whole organization") }, ...(teams.data?.items.map((x) => ({ value: x.scope, name: x.name })) ?? [])]}
      />
    </FormButton>
  );
}

function Addresses() {
  const read = useRead("outgoing.list", {});
  return (
    <Page title={t("Outgoing web requests")} actions={<NewAddress />}>
      <Loaded
        read={read}
        empty={(r) =>
          r.addresses.length === 0 && (
            <Notice title={t("No other service is told")}>
              <p>{t("Add the web address of a service of yours, and Plumbline tells it what happens as signed requests. You can see here whether each one arrived.")}</p>
            </Notice>
          )
        }
      >
        {(r) => (
          <Rows label={t("Outgoing web requests")}>
            {r.addresses.map((a) => (
              <Row key={a.id} to={`/outgoing/${a.id}`} title={a.name} meta={<span className="mono long">{a.url}</span>} status={<AddressState address={a} />} />
            ))}
          </Rows>
        )}
      </Loaded>
    </Page>
  );
}

function Stretch(p: { address: string; failed: boolean; after: string | undefined; onMore?: (next: string) => void }) {
  // A new request comes just after what it tells about, and nothing says so. Older ones only change while they are sent.
  const read = useRead("outgoing.deliveries", { address: p.address, failed: p.failed, ...(p.after ? { after: p.after } : {}) }, true, (r) => !p.after || r.items.some(sending));
  const next = read.data?.next;
  return (
    <>
      {read.data?.items.map((d) => (
        <Row key={d.id} to={`/outgoing/${p.address}/${d.id}`} title={said(d.kind)} meta={<Time at={d.created} />} status={<DeliveryState delivery={d} />} />
      ))}
      {p.onMore && next && (
        <li>
          <More next={next} busy={read.isFetching} onMore={() => p.onMore?.(next)} />
        </li>
      )}
    </>
  );
}

function Deliveries(p: { address: string; failed: boolean }) {
  const go = useNavigate();
  const [after, setAfter] = useState<string[]>([]);
  const first = useRead("outgoing.deliveries", { address: p.address, failed: p.failed });
  return (
    <Loaded
      read={first}
      empty={(r) =>
        r.items.length === 0 && (
          <Notice title={t("Nothing here")}>
            <p>{p.failed ? t("Everything arrived, or is still being tried.") : t("Nothing has been sent yet. Send a test to see whether it arrives.")}</p>
          </Notice>
        )
      }
    >
      {() => (
        <>
          {p.failed && <Act op="outgoing.repeat_failed" input={{ address: p.address }} onDone={(w) => void go(`/activity/work/${w.id}`)} />}
          <Rows label={t("Requests")}>
            {[undefined, ...after].map((a, i) => (
              <Stretch key={a ?? "first"} address={p.address} failed={p.failed} after={a} {...(i === after.length ? { onMore: (next: string) => setAfter([...after, next]) } : {})} />
            ))}
          </Rows>
        </>
      )}
    </Loaded>
  );
}

const crumbs = [{ name: t("Outgoing web requests"), to: "/outgoing" }];

function Address(p: { failed?: boolean }) {
  const { id = "" } = useParams();
  const go = useNavigate();
  const read = useRead("outgoing.address", { address: id });
  return (
    <Loaded read={read}>
      {(a) => (
        <ObjectPage
          subject={`outgoing_address:${a.id}`}
          title={a.name}
          crumbs={crumbs}
          status={<AddressState address={a} />}
          actions={
            <>
              {a.active && <Act op="outgoing.try" input={{ address: a.id }} icon={Send} primary />}
              <FormButton
                op="outgoing.edit"
                icon={<Pencil aria-hidden="true" />}
                label={t("Edit")}
                editing={`outgoing_address:${a.id}`}
                submit={t("Save")}
                input={(form) => ({ address: a.id, name: String(form.get("name")), url: String(form.get("url")), kinds: words(form, "kinds") })}
              >
                <AddressFields address={a} />
              </FormButton>
              <Act
                op="outgoing.edit"
                input={{ address: a.id, active: !a.active }}
                label={a.active ? t("Stop sending") : t("Start sending")}
                done={a.active ? t("Nothing more is sent") : t("Sending again")}
                undo={() => ({ op: "outgoing.edit", input: { address: a.id, active: a.active } })}
              />
              <Act op="outgoing.remove" input={{ address: a.id }} label={t("Remove")} onDone={() => void go("/outgoing")} />
            </>
          }
          side={
            <Side title={t("Details")}>
              <Facts
                facts={[
                  [t("Web address"), <span key="url" className="mono long">{a.url}</span>],
                  [t("Sends"), a.kinds.length ? list(a.kinds) : t("Everything")],
                  [t("From where"), a.place === ORG ? t("The whole organization") : <Reference key="place" subject={a.place} />],
                  [t("Sees what is visible to"), <By key="by" of={{ member: a.by, client: a.client ?? null }} />],
                  [t("Key for checking"), <span key="key" className="mono long">{a.public_key}</span>],
                ]}
              />
            </Side>
          }
        >
          {a.problem && (
            <div className="notice boxed" role="status">
              <strong>{t("Plumbline stopped sending here")}</strong>
              <p>{t(a.problem)}</p>
            </div>
          )}
          <Section title={t("Requests")}>
            <Tabs
              label={t("Which requests")}
              at={p.failed ? `/outgoing/${a.id}/failed` : `/outgoing/${a.id}`}
              tabs={[
                { to: `/outgoing/${a.id}`, name: t("All") },
                { to: `/outgoing/${a.id}/failed`, name: t("Did not arrive") },
              ]}
            />
            <Deliveries key={`${a.id}:${p.failed}`} address={a.id} failed={p.failed ?? false} />
          </Section>
        </ObjectPage>
      )}
    </Loaded>
  );
}

const pretty = (body: string): string => {
  try {
    return JSON.stringify(JSON.parse(body), null, 2);
  } catch {
    return body;
  }
};

const came = (x: Attempt): string => {
  if (!x.problem) return t("It arrived.");
  if (x.status && x.status >= 400) return t("It answered with status {status}. Any status from 200 to 299 means that it arrived.", { status: String(x.status) });
  return t(x.problem);
};

function Attempts(p: { delivery: Delivery }) {
  const d = p.delivery;
  return (
    <Section title={t("Attempts")}>
      {d.attempts.length === 0 && <p className="muted">{t("It is about to be sent for the first time.")}</p>}
      <ol className="attempts">
        {d.attempts.map((x) => (
          <li key={x.at}>
            <Time at={x.at} style="clock" />
            <span>{came(x)}</span>
            {x.status && !x.problem && <span className="muted small">{t("Status {status}", { status: String(x.status) })}</span>}
            <span className="muted small tabular">{t("{n} ms", { n: x.milliseconds })}</span>
          </li>
        ))}
      </ol>
      {d.next && d.attempts.length > 0 && (
        <p className="muted">
          {t("It is tried again by itself, for about three days.")} <Time at={d.next} />
        </p>
      )}
    </Section>
  );
}

function OneDelivery() {
  const { id = "", delivery = "" } = useParams();
  const read = useRead("outgoing.delivery", { delivery }, true, sending);
  const address = useRead("outgoing.address", { address: id });
  const again = (d: Delivery): ReactNode => (d.attempts.length > 0 ? <Act op="outgoing.repeat" input={{ delivery: d.id }} primary /> : null);
  return (
    <Loaded read={read}>
      {(d) => (
        <Page title={said(d.kind)} crumbs={[...crumbs, { name: address.data?.name ?? id, to: `/outgoing/${id}` }]} actions={again(d)}>
          <p className="facts">
            <DeliveryState delivery={d} />
            <span className="muted">{plural(d.attempts.length, { one: "{n} attempt", other: "{n} attempts" })}</span>
            <span className="mono muted">{d.id}</span>
          </p>
          <Attempts delivery={d} />
          <Section title={t("What is sent")}>
            <pre className="request" tabIndex={0} aria-label={t("What is sent")}>
              {pretty(d.body)}
            </pre>
          </Section>
        </Page>
      )}
    </Loaded>
  );
}

export function Outgoing() {
  return (
    <Routes>
      <Route path=":id/failed" element={<Address failed />} />
      <Route path=":id/:delivery" element={<OneDelivery />} />
      <Route path=":id" element={<Address />} />
      <Route path="*" element={<Addresses />} />
    </Routes>
  );
}
