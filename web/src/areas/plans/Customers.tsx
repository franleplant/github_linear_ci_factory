// What customers ask for, who is in touch with them, and the messages that tell them it is there
// (PLAN-17). Only those who were let in see any of it. On a ticket others see how many want it.
import { Link2, MessageSquareQuote, Pencil, Plus, Send, Trash2 } from "lucide-react";
import { type ReactNode, useState } from "react";
import { useNavigate, useParams } from "react-router";
import { useAct, useAll, useRead } from "../../api/client";
import type { Customer, CustomerNews, CustomerRequest, HowTold, Matters, Ops, SaidIn } from "../../api/ops.gen";
import { number, plural, t } from "../../text";
import { Act, By, Facts, FormButton, Loaded, MessageButton, Notice, ObjectPage, PlaceAccess, Reaches, Reference, RefusalText, Row, Rows, Said, Section, SelectField, Side, StatusMark, Tag, TextField, ThingsField, Time, Who, useMembers, yoursFirst } from "../../ui";
import { LikeIt } from "../tickets/Like";
import { TicketRows } from "../tickets/state";
import "./plans.css";

type CustomerDetail = Ops["customers.get"]["output"];
const matters: Record<Matters, string> = {
  blocking: t("They cannot go on without it"),
  important: t("Important to them"),
  nice_to_have: t("Nice to have"),
};
const saidIn: Record<SaidIn, string> = {
  chat: t("In chat"),
  email: t("By email"),
  form: t("Through the public form"),
  service: t("In a connected service"),
  elsewhere: t("In a call, or elsewhere"),
};
const optionsOf = (names: Record<string, string>) => Object.entries(names).map(([value, name]) => ({ value, name }));
const text = (form: FormData, name: string): string => String(form.get(name) ?? "").trim();

function CustomerFields(p: { of?: Customer }) {
  const people = [...useMembers().values()].filter((m) => m.kind === "person");
  const me = useRead("access.me", {}).data?.id;
  return (
    <>
      <TextField name="name" label={t("Name")} required autoFocus maxLength={200} defaultValue={p.of?.name ?? ""} />
      <TextField name="email" label={t("Email address")} type="email" hint={t("What they write from there to a team is recorded as a request of theirs.")} defaultValue={p.of?.email ?? ""} />
      <SelectField key={me} name="contact" label={t("Who is in touch with them")} hint={t("They get a draft when something this customer asked for is done.")} defaultValue={p.of?.contact ?? me ?? ""} options={people.map((m) => ({ value: m.id, name: m.name }))} />
      <TextField name="note" label={t("What to know about them")} rows={3} defaultValue={p.of?.note ?? ""} />
    </>
  );
}
const customerOf = (form: FormData) => ({ name: text(form, "name"), email: text(form, "email") || null, contact: text(form, "contact") || null, note: String(form.get("note") ?? "") });

export function NewCustomer() {
  const go = useNavigate();
  // Whoever was not let in cannot add one either.
  if (useAll("customers.list", {}).error?.refusal.code === "not_found") return null;
  return (
    <FormButton op="customers.save" primary label={t("New customer")} icon={<Plus aria-hidden="true" />} submit={t("Add customer")} input={customerOf} onDone={(c) => void go(`/plans/customers/${c.id}`)}>
      <CustomerFields />
    </FormButton>
  );
}

/** What someone asked for. Give a customer, or the ticket or goal it is about. */
function RequestFields(p: { of?: CustomerRequest; customer?: string }) {
  const customers = useAll("customers.list", {}, !p.customer && !p.of).data?.items ?? [];
  return (
    <>
      {!p.customer && !p.of && <SelectField key={customers.length} name="customer" label={t("Customer")} choose={customers.length > 1} options={customers.map((c) => ({ value: c.customer.id, name: c.customer.name }))} />}
      <TextField name="text" label={t("What they ask for")} hint={t("In their words, as far as you can.")} required autoFocus rows={4} defaultValue={p.of?.text ?? ""} />
      <SelectField name="matters" label={t("How much it matters to them")} defaultValue={p.of?.matters ?? "important"} options={optionsOf(matters)} />
      <SelectField name="said_in" label={t("Where they said it")} defaultValue={p.of?.said_in ?? "elsewhere"} options={optionsOf(saidIn)} />
      <TextField name="link" label={t("Link to it")} hint={t("Such as the address of a message or of a case in your help desk.")} defaultValue={p.of?.link ?? ""} />
    </>
  );
}
const requestOf = (form: FormData) => ({ text: text(form, "text"), matters: text(form, "matters") as Matters, said_in: text(form, "said_in") as SaidIn, link: text(form, "link") || null });
const links = (form: FormData): string[] => form.getAll("about").map(String);

function OneRequest(p: { of: CustomerRequest; who?: ReactNode; canEdit: boolean; fault?: boolean | undefined }) {
  const { of: r } = p;
  const edit = { request: r.id, customer: r.customer };
  return (
    <li>
      <header>
        {p.who}
        {r.matters === "blocking" ? <Tag tone="wait">{p.fault ? t("It stops their work") : matters.blocking}</Tag> : <span className="muted small">{matters[r.matters]}</span>}
        <span className="muted small">{saidIn[r.said_in]}</span>
        <span className="muted small">
          <Time at={r.at} />
        </span>
        {r.link?.startsWith("message:") && <Reference subject={r.link} />}
        {r.link?.startsWith("http") && (
          <a href={r.link} rel="noreferrer noopener" target="_blank">
            {t("Where they said it")}
          </a>
        )}
        {p.canEdit && (
          <span className="wish-actions">
            <FormButton op="customers.ask" compact label={t("Edit request")} icon={<Pencil aria-hidden="true" />} submit={t("Save")} input={(form) => ({ ...edit, ...requestOf(form), about: p.who ? r.about : links(form) })}>
              <RequestFields of={r} />
              {!p.who && <ThingsField name="about" label={t("Tickets and projects")} kinds={["ticket", "project"]} defaultValue={r.about} />}
            </FormButton>
            <Act op="customers.remove_request" compact icon={Trash2} input={{ request: r.id }} />
          </span>
        )}
      </header>
      <Said text={r.text} />
      {!p.who && (
        <footer>
          {r.about.map((s) => (
            <span key={s} className="wish-about">
              <Reference subject={s} /> <Reaches subject={s} when={s.startsWith("ticket:")} />
            </span>
          ))}
          {r.about.length === 0 && <span className="muted">{t("Not linked to a ticket or project yet")}</span>}
          {r.about.length === 0 && p.canEdit && <PlanIt of={r} />}
        </footer>
      )}
    </li>
  );
}

/** For what nobody planned yet: a ticket with the request linked to it, or the link alone if there is one already. */
function PlanIt(p: { of: CustomerRequest }) {
  const { id: request, customer, text: said, matters: much, said_in, link, about } = p.of;
  const teams = yoursFirst(useAll("access.teams", {}).data?.items ?? []).map((x) => ({ value: x.scope.slice("team:".length), name: x.name }));
  return (
    <FormButton op="customers.create_ticket" icon={<Plus aria-hidden="true" />} label={t("New ticket")} submit={t("Create ticket")} input={(form) => ({ request, team: text(form, "team") || (teams[0]?.value ?? ""), title: text(form, "title"), description: String(form.get("description") ?? "") })}>
      {teams.length > 1 && <SelectField name="team" label={t("Team")} options={teams} />}
      <TextField name="title" label={t("Title")} required autoFocus maxLength={500} />
      <LikeIt act={(ticket) => <Act op="customers.ask" icon={Link2} label={t("Link to this one")} input={{ request, customer, text: said, matters: much, said_in, link: link ?? null, about: [...about, `ticket:${ticket}`] }} />} />
      <TextField name="description" label={t("Description")} hint={t("Everyone in the team reads this, so leave out who the customer is.")} rows={5} defaultValue={said} />
    </FormButton>
  );
}

/** So many are shown at once beside the work. What matters most to them comes first. */
const FEW = 3;
/** On a ticket or a goal: how many customers want it, and who, for those who may know. */
export function WantedBy(p: { about: string; /** It is about a fault, which they report and do not want. */ fault?: boolean }) {
  const [everyone, setEveryone] = useState(false);
  const all = useRead("customers.wanting", { about: p.about }).data;
  if (!all || (all.customers === 0 && !all.can_ask)) return null;
  return (
    <Section
      folded={all.customers === 0}
      note={all.customers === 0 && (p.fault ? t("Nobody has reported it") : t("Nobody has asked for it"))}
      title={
        p.fault
          ? all.customers > 0
            ? plural(all.customers, { one: "1 customer reported this", other: "{n} customers reported this" })
            : t("Customers who reported this")
          : all.customers > 0
            ? plural(all.customers, { one: "1 customer wants this", other: "{n} customers want this" })
            : t("Customers who want this")
      }
      actions={
        all.can_ask && (
          <FormButton op="customers.ask" label={p.fault ? t("Record a report") : t("Record a request")} icon={<MessageSquareQuote aria-hidden="true" />} submit={t("Record")} input={(form) => ({ customer: text(form, "customer"), ...requestOf(form), about: [p.about] })}>
            <RequestFields />
          </FormButton>
        )
      }
    >
      {all.requests?.length ? (
        <>
          <ul className="wishes-of-customers">
            {all.requests.slice(0, everyone ? undefined : FEW).map((r) => (
              <OneRequest key={r.request.id} of={r.request} who={<Reference subject={`customer:${r.request.customer}`} plain />} canEdit={all.can_ask} fault={p.fault} />
            ))}
          </ul>
          {!everyone && all.requests.length > FEW && (
            <button type="button" className="button" onClick={() => setEveryone(true)}>
              {t("Show all {n} requests", { n: number(all.requests.length) })}
            </button>
          )}
        </>
      ) : (
        <p className="muted">{all.customers > 0 ? t("Who they are is shown to those who may see customers.") : t("Did a customer write or say something about this? Record it, and whoever is in touch with them hears when it is done.")}</p>
      )}
    </Section>
  );
}

const states: Record<CustomerNews["state"], { name: string; mark: "empty" | "done" | "crossed" }> = {
  draft: { name: t("Waits to be sent"), mark: "empty" },
  sent: { name: t("They were told"), mark: "done" },
  dropped: { name: t("Not sent"), mark: "crossed" },
};
function News(p: { of: CustomerNews; customer: Customer; canSend: boolean }) {
  const { of: n } = p;
  const tell = useAct("customers.tell");
  const [draft, setDraft] = useState(n.text);
  const send = (how: HowTold) => tell.mutate({ news: n.id, how, ...(draft !== n.text ? { text: draft } : {}) });
  const waits = n.state === "draft" && p.canSend;
  return (
    <li id={`news-${n.id}`}>
      <header>
        <StatusMark mark={states[n.state].mark} {...(n.state === "draft" ? { tone: "wait" as const } : {})}>
          {n.state === "sent" && n.emailed ? t("Sent by email") : states[n.state].name}
        </StatusMark>
        {n.about && <Reference subject={n.about} />}
        {n.ended_by && <By of={n.ended_by} />}
        <Time at={n.ended_at ?? n.at} />
      </header>
      {waits ? (
        <div className="field">
          <label htmlFor={`text-${n.id}`}>{t("Message to {name}", { name: p.customer.name })}</label>
          <textarea id={`text-${n.id}`} rows={7} dir="auto" value={draft} onChange={(e) => setDraft(e.target.value)} />
        </div>
      ) : (
        <Said text={n.text} />
      )}
      {waits && (
        <footer>
          {p.customer.email && (
            <button type="button" className="button primary" disabled={tell.isPending} onClick={() => send("email")}>
              <Send aria-hidden="true" />
              {t("Send to {address}", { address: p.customer.email })}
            </button>
          )}
          <button type="button" className="button" disabled={tell.isPending} onClick={() => send("yourself")}>
            {t("I told them myself")}
          </button>
          <button type="button" className="button" disabled={tell.isPending} onClick={() => send("not_at_all")}>
            {t("Do not send")}
          </button>
        </footer>
      )}
      <RefusalText error={tell.error} />
    </li>
  );
}

export function OneCustomer() {
  const { id = "" } = useParams();
  const read = useRead("customers.get", { customer: id });
  const go = useNavigate();
  return <Loaded read={read}>{(d) => <Page of={d} onGone={() => void go("/plans/customers")} />}</Loaded>;
}
function Page(p: { of: CustomerDetail; onGone: () => void }) {
  const { customer: c, requests, news, can_edit, can_remove } = p.of;
  return (
    <ObjectPage
      subject={`customer:${c.id}`}
      title={c.name}
      crumbs={[
        { to: "/plans", name: t("Plans") },
        { to: "/plans/customers", name: t("Customers") },
      ]}
      actions={
        can_edit && (
            <FormButton op="customers.ask" primary label={t("Record a request")} icon={<MessageSquareQuote aria-hidden="true" />} submit={t("Record")} input={(form) => ({ customer: c.id, ...requestOf(form), about: links(form) })}>
              <RequestFields customer={c.id} />
              <ThingsField name="about" label={t("Tickets and projects")} kinds={["ticket", "project"]} />
            </FormButton>
        )
      }
      more={
        can_edit && (
          <>
            <FormButton op="customers.save" label={t("Edit customer")} icon={<Pencil aria-hidden="true" />} submit={t("Save")} editing={`customer:${c.id}`} input={(form) => ({ customer: c.id, ...customerOf(form) })}>
              <CustomerFields of={c} />
            </FormButton>
            {can_remove && <Act op="customers.remove" input={{ customer: c.id }} icon={Trash2} onDone={p.onGone} />}
          </>
        )
      }
      side={
        <Side title={t("Details")}>
          <Facts
            facts={[
              [t("In touch with them"), <Who key="contact" id={c.contact} />],
              ...(c.email ? [[t("Email address"), <bdi key="email">{c.email}</bdi>] as [string, ReactNode]] : []),
              [t("Added by"), <By key="by" of={c.by} />],
            ]}
          />
        </Side>
      }
    >
      {c.note && <Said text={c.note} />}
      {news.length > 0 && (
        <Section title={t("What to tell them")}>
          <ul className="wishes-of-customers">
            {news.map((n) => (
              <News key={n.id} of={n} customer={c} canSend={can_edit} />
            ))}
          </ul>
        </Section>
      )}
      <Section title={t("What they asked for")}>
        {requests.length === 0 && <p className="muted">{t("Nothing yet.")}</p>}
        <ul className="wishes-of-customers">
          {requests.map((r) => (
            <OneRequest key={r.id} of={r} canEdit={can_edit} />
          ))}
        </ul>
      </Section>
    </ObjectPage>
  );
}

function Senders() {
  const read = useRead("customers.senders", {});
  const workflows = useAll("workflows.list", {}).data?.items ?? [];
  const set = useAct("customers.let_send");
  const allowed = new Set(read.data?.workflows.map((w) => w.workflow));
  const others = workflows.filter((w) => !allowed.has(w.id));
  if (!read.data || (!read.data.can_change && allowed.size === 0)) return null;
  return (
    <Section title={t("Who writes to customers")}>
      <p className="muted">{t("A person sends each message, unless a workflow is let to do it.")}</p>
      <ul className="plain">
        {read.data.workflows.map((w) => (
          <li key={w.workflow}>
            <Reference subject={`workflow:${w.workflow}`} /> <By of={w.by} />{" "}
            {read.data?.can_change && (
              <button type="button" className="button" onClick={() => set.mutate({ workflow: w.workflow, allowed: false })}>
                {t("No longer")}
              </button>
            )}
          </li>
        ))}
      </ul>
      {read.data.can_change && others.length > 0 && (
        <FormButton op="customers.let_send" label={t("Let a workflow write to customers")} submit={t("Allow")} input={(form) => ({ workflow: text(form, "workflow"), allowed: true })}>
          <SelectField name="workflow" label={t("Workflow")} options={others.map((w) => ({ value: w.id, name: w.name }))} />
        </FormButton>
      )}
      <RefusalText error={set.error} />
    </Section>
  );
}

/** Open tickets of every team that customers asked for, what most of them want first. */
function MostWanted() {
  const [limit, setLimit] = useState(5);
  const read = useRead("views.show", { look: { sort: "wanted" }, limit: 100 });
  const wanted = (read.data?.groups.flatMap((g) => g.tickets) ?? []).filter((x) => (x.wanted ?? 0) > 0);
  if (wanted.length === 0) return null;
  return (
    <Section title={t("What most of them want")}>
      <TicketRows label={t("What most of them want")} tickets={wanted.slice(0, limit)} />
      {wanted.length > limit && (
        <button type="button" className="button wanted-more" onClick={() => setLimit(wanted.length)}>
          {t("Show all {n} tickets", { n: number(wanted.length) })}
        </button>
      )}
    </Section>
  );
}

const waits = (c: Ops["customers.list"]["output"]["items"][number]): string => {
  if (c.drafts > 0) return plural(c.drafts, { one: "1 message waits to be sent", other: "{n} messages wait to be sent" });
  return c.blocking > 0 ? plural(c.blocking, { one: "Cannot go on without 1 of them", other: "Cannot go on without {n} of them" }) : "";
};

/** Who can let someone in, so that they need not look for them. */
function WhoLetsIn() {
  const all = [...useMembers().values()].filter((m) => m.active && m.kind === "person" && (m.role === "owner" || m.role === "admin"));
  return (
    <ul className="plain lets-in">
      {all.slice(0, FEW).map((m) => (
        <li key={m.id}>
          <Who id={m.id} /> <MessageButton to={m.id} name={m.name} />
        </li>
      ))}
    </ul>
  );
}

export function Customers() {
  const read = useAll("customers.list", {});
  if (read.error?.refusal.code === "not_found")
    return (
      <Notice title={t("You were not let in here")} state="no-access">
        <p>{t("Customers are kept apart, because not everyone should see their names. Tickets still say how many customers want them. Ask one of these to let you in:")}</p>
        <WhoLetsIn />
        <button type="button" className="button" onClick={() => void read.refetch()}>
          {t("Try again")}
        </button>
      </Notice>
    );
  return (
    <Loaded read={read}>
      {(all) => (
        <>
          {all.items.length === 0 ? (
            <Notice title={t("No customers yet")}>
              <p>{t("Record what customers ask for, link it to tickets and projects, and see what most of them want. When it is done, whoever is in touch with them gets a draft to send.")}</p>
              <p>{t("Only administrators see customers at first. Once the first one is here, you can let others in below.")}</p>
            </Notice>
          ) : (
            <Rows label={t("Customers")}>
              {all.items.map((c) => (
                <Row
                  key={c.customer.id}
                  to={`/plans/customers/${c.customer.id}`}
                  title={c.customer.name}
                  meta={
                    <span className="project-meta">
                      {c.open > 0 ? plural(c.open, { one: "1 open request", other: "{n} open requests" }) : c.requests > 0 ? t("Nothing open") : t("Nothing asked yet")} <Who id={c.customer.contact} />
                    </span>
                  }
                  status={
                    waits(c) && (
                      <StatusMark mark="empty" tone="wait">
                        {waits(c)}
                      </StatusMark>
                    )
                  }
                />
              ))}
            </Rows>
          )}
          {all.items.length > 0 && <MostWanted />}
          {all.items.length > 0 && (
            <details className="fold">
              <summary>{t("Who may see customers, and who writes to them")}</summary>
              <Senders />
              <PlaceAccess place="customers" />
            </details>
          )}
        </>
      )}
    </Loaded>
  );
}
