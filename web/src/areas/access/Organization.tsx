import "./access.css";
import { Download } from "lucide-react";
import { type FormEvent, type ReactNode, useState } from "react";
import { useLocation } from "react-router";
import { type Refused, call, keepProviderSecret, org, useBack, useRead } from "../../api/client";
import { type AuditEntry, type Ops, events, ops } from "../../api/ops.gen";
import { fromServer, plural, t } from "../../text";
import { Review, Reviews } from "./Reviews";
import {
  Act,
  CheckField,
  Copyable,
  Facts,
  FormButton,
  Loaded,
  More,
  Notice,
  Page,
  Picker,
  Reference,
  RefusalText,
  Section,
  SelectField,
  StatusMark,
  Tabs,
  Tag,
  TextField,
  Time,
  Who,
  longSecret,
  toast,
  useMembers,
  useSecret,
  usePrefs,
} from "../../ui";

function General() {
  const read = useRead("access.organization", {});
  return (
    <Loaded read={read}>
      {(o) => (
        <>
          <Facts
            facts={[
              [t("Name"), <bdi key="name">{o.name}</bdi>],
              [t("In addresses"), <span key="org" className="mono">{org()}</span>],
              [t("Trusted"), o.trusts_members ? t("What any member writes") : t("What those write who can write where it is")],
            ]}
          />
          <p className="muted">{t("Agents do not act on content from anyone else until a person with write access accepts it.")}</p>
          <div>
            <FormButton op="access.change_organization" editing="organization" submit={t("Save")} input={(form) => ({ name: String(form.get("name")), trusts_members: form.get("trust") === "on" })}>
              <TextField name="name" label={t("Name")} required autoFocus defaultValue={o.name} maxLength={100} />
              <CheckField
                name="trust"
                label={t("Trust what any member writes")}
                hint={t("Agents then also act on content by members who could not have made the change themselves.")}
                defaultChecked={o.trusts_members ?? false}
              />
            </FormButton>
          </div>
          <Deleting />
        </>
      )}
    </Loaded>
  );
}

/** Only for its owners. It stops at once, and they can restore it for a while from their account (ACC-13). */
function Deleting() {
  const o = useRead("access.organization", {}).data;
  const me = useRead("access.me", {}).data;
  if (!o || me?.role !== "owner") return null;
  return (
    <Section title={t("Delete the organization")}>
      <p className="muted">{t("It stops at once for everyone, with everything in it. An owner can restore it for 30 days. Then all of it is erased for good.")}</p>
      <div>
        <FormButton op="access.delete_organization" lasting={t("It stops at once. For 30 days an owner can restore it, under Your organizations.")} input={(form) => ({ name: String(form.get("name")) })} onDone={() => location.assign("/account")}>
          <p>{t("Export what you want to keep first. Agents, workflows and connections stop too, and links to it show nothing.")}</p>
          <TextField name="name" label={t("Write {name} to delete it", { name: o.name })} required autoFocus autoComplete="off" />
        </FormButton>
      </div>
    </Section>
  );
}

/** Names of standards, which are the same in every language. */
const STANDARDS = { oidc: "OpenID Connect", saml: "SAML 2.0" };
type SignOn = Ops["access.single_sign_on"]["output"];

function SetUp(p: { now: SignOn }) {
  const { provider, required, joins } = p.now;
  const oidc = provider && "oidc" in provider ? provider.oidc : undefined;
  const saml = provider && "saml" in provider ? provider.saml : undefined;
  const [kind, setKind] = useState(saml ? "saml" : "oidc");
  return (
    <FormButton
      op="access.set_single_sign_on"
      editing="organization"
      primary={!provider}
      submit={t("Save")}
      label={provider ? t("Change single sign-on") : t("Set up single sign-on")}
      input={(form) => {
        const text = (name: string) => String(form.get(name)).trim();
        return {
          provider:
            kind === "oidc"
              ? { oidc: { issuer: text("issuer"), client: text("client") } }
              : { saml: { issuer: text("issuer"), address: text("address"), certificates: text("certificates").match(/-----BEGIN[^-]*-----[^-]*-----END[^-]*-----/g) ?? [text("certificates")] } },
          joins: form.get("joins") === "on",
          required: form.get("required") === "on",
        };
      }}
    >
      <fieldset className="choices">
        <legend>{t("What the provider speaks")}</legend>
        {Object.entries(STANDARDS).map(([value, name]) => (
          <label key={value}>
            <input type="radio" name="kind" checked={kind === value} onChange={() => setKind(value)} />
            <bdi>{name}</bdi>
          </label>
        ))}
      </fieldset>
      {kind === "oidc" ? (
        <>
          <TextField key="oidc" name="issuer" label={t("Issuer")} hint={t("The provider's address, exactly as it writes it itself.")} type="url" required mono {...(oidc ? { defaultValue: oidc.issuer } : {})} />
          <TextField name="client" label={t("Client ID")} hint={t("What the provider calls Plumbline.")} required mono {...(oidc ? { defaultValue: oidc.client } : {})} />
        </>
      ) : (
        <>
          <TextField key="saml" name="issuer" label={t("Entity ID of the provider")} required mono {...(saml ? { defaultValue: saml.issuer } : {})} />
          <TextField name="address" label={t("Where it signs people in")} type="url" required mono {...(saml ? { defaultValue: saml.address } : {})} />
          <TextField name="certificates" label={t("Its certificate")} hint={t("With its BEGIN and END lines. Two, while the provider changes from one to the other.")} rows={6} required mono {...(saml ? { defaultValue: saml.certificates.join("\n") } : {})} />
        </>
      )}
      <CheckField name="joins" label={t("Whoever the provider knows can join")} hint={t("Otherwise they have to be invited, or added by the provider.")} defaultChecked={joins} />
      <CheckField name="required" label={t("Members have to use it")} hint={t("Owners can still sign in another way, so that a broken provider locks nobody out for good.")} defaultChecked={required} />
    </FormButton>
  );
}

function ProviderSecret(p: { has: boolean }) {
  const [error, setError] = useState<Refused | null>(null);
  const submit = async (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    const form = e.currentTarget;
    setError(null);
    try {
      await keepProviderSecret(String(new FormData(form).get("secret")).trim());
      form.reset();
      toast({ text: t("The secret is set") });
    } catch (e) {
      setError(e as Refused);
    }
  };
  return (
    <form className="ask-one" onSubmit={(e) => void submit(e)}>
      <TextField name="secret" label={t("Client secret")} hint={p.has ? t("One is set. It cannot be shown, only replaced.") : t("If the provider gave one. Kept encrypted, and never shown again.")} type="password" required />
      <button type="submit" className="button">
        {t("Set secret")}
      </button>
      <RefusalText error={error} />
    </form>
  );
}

function Provisioning(p: { on: boolean }) {
  const { secret, hash, next } = useSecret(longSecret);
  const [shown, setShown] = useState("");
  return (
    <Section title={t("Members managed by the provider")}>
      <p className="muted">{t("With SCIM 2.0, the provider adds people when they start and removes them when they leave, by itself. A team can also follow one of its groups, which is chosen on the page of the team.")}</p>
      <Copyable label={t("Address for the provider")} value={`${location.origin}/scim/${org()}`} />
      {shown && <Copyable label={t("Secret for the provider")} hint={t("It is not shown again.")} value={shown} />}
      <div className="actions">
        <Act
          op="access.set_provisioning"
          input={{ hash }}
          label={p.on ? t("Get a new secret") : t("Let the provider manage members")}
          onDone={() => {
            setShown(secret);
            next();
          }}
        />
        {p.on && <Act op="access.set_provisioning" input={{}} label={t("Stop")} asks={t("The provider can no longer add or remove members, and its secret stops working. Everyone who is here stays.")} onDone={() => setShown("")} />}
      </div>
    </Section>
  );
}

function SigningIn() {
  const read = useRead("access.single_sign_on", {});
  const site = location.origin;
  return (
    <Loaded read={read}>
      {(now) => (
        <>
          {!now.provider ? (
            <Notice title={t("Members sign in with their own accounts")}>
              <p>{t("With single sign-on, they use the identity provider your organization already has, such as Okta, Entra or Google.")}</p>
              <SetUp now={now} />
            </Notice>
          ) : (
            <Section title={t("Identity provider")} actions={<SetUp now={now} />}>
              <Facts
                facts={
                  "oidc" in now.provider
                    ? [
                        [t("Speaks"), <bdi key="speaks">{STANDARDS.oidc}</bdi>],
                        [t("Issuer"), <span key="issuer" className="mono">{now.provider.oidc.issuer}</span>],
                        [t("Members"), now.required ? t("Have to use it") : t("Can use it")],
                      ]
                    : [
                        [t("Speaks"), <bdi key="speaks">{STANDARDS.saml}</bdi>],
                        [t("Entity ID"), <span key="issuer" className="mono">{now.provider.saml.issuer}</span>],
                        [t("Members"), now.required ? t("Have to use it") : t("Can use it")],
                      ]
                }
              />
              <div>
                <Act op="access.set_single_sign_on" input={{}} label={t("Turn off single sign-on")} asks={t("Members sign in with their own accounts from then on. To use the provider again, set it up again.")} />
              </div>
            </Section>
          )}
          <Section title={t("What the provider needs to know")}>
            <Copyable label={t("Where it sends people back")} value={`${site}/auth/sso/back`} />
            <Copyable label={t("Entity ID of Plumbline, for SAML")} value={`${site}/${org()}`} />
            <Copyable label={t("Metadata, for SAML")} value={`${site}/auth/sso/${org()}/metadata`} />
          </Section>
          {now.provider && "oidc" in now.provider && <ProviderSecret has={now.has_secret} />}
          <Provisioning on={now.provisioning} />
        </>
      )}
    </Loaded>
  );
}

const kinds = Object.keys(events).filter((k) => /^(access|access_review|invitation|member|organization|team|token)\./.test(k));

/** The access token or connected program that acted for someone (ACC-11). */
function Program(p: { member: string; client: string }) {
  const who = useRead("access.who", p);
  return <Tag>{who.data?.client ? t("Through {program}", { program: who.data.client }) : t("Through a program")}</Tag>;
}

function Entry(p: { entry: AuditEntry }) {
  const { entry: x } = p;
  // What Plumbline did by itself has no operation with a title. What happened then says it all.
  const op = x.operation in ops ? t(ops[x.operation as keyof typeof ops].title) : "";
  const about = [...new Set(x.events.map((e) => (e as { subject?: string }).subject ?? "").filter(Boolean))];
  const { full } = usePrefs();
  const happened = x.events.map((e, i) => (
    <p key={`${e.kind} ${i}`} className="muted small">
      {t(events[e.kind] ?? e.kind)}
    </p>
  ));
  return (
    <li className="audit-entry">
      <span className="muted small">
        <Time at={x.at} />
      </span>
      <div>
        <div className="audit-by">
          {x.by.member ? <Who id={x.by.member} /> : <span className="who">{t("Plumbline")}</span>}
          {op ? (
            <details open={full}>
              <summary>{op}</summary>
              {happened}
              <p className="muted small">
                {t("Asked for by")} <span className="mono">{x.route}</span>
              </p>
            </details>
          ) : (
            <div>{happened}</div>
          )}
        </div>
        <p className="audit-about">
          {about.map((s) => (
            <Reference key={s} subject={s} />
          ))}
          {x.by.client && <Program member={x.by.member} client={x.by.client} />}
        </p>
      </div>
    </li>
  );
}

type Asked = Ops["access.audit"]["input"];
/** All of it, page by page, as one file with a line for each entry. */
async function download(asked: Asked): Promise<void> {
  const lines: string[] = [];
  for (let before: number | null | undefined; ; ) {
    const page = await call("access.audit", { ...asked, limit: 1000, ...(before ? { before } : {}) });
    lines.push(...page.entries.map((e) => JSON.stringify(e)));
    before = page.next;
    if (!before) break;
  }
  const link = document.createElement("a");
  link.href = URL.createObjectURL(new Blob([`${lines.join("\n")}\n`], { type: "application/jsonl" }));
  link.download = `${org()}-audit.jsonl`;
  link.click();
  URL.revokeObjectURL(link.href);
  toast({ text: plural(lines.length, { one: "{n} entry downloaded", other: "{n} entries downloaded" }) });
}

/** Only there while something is held up, which is a defect or a full disk and nothing a person did. */
function HeldUp() {
  const read = useRead("access.held_up", {});
  const [first] = read.data?.items ?? [];
  if (!read.data || !first) return null;
  const n = read.data.items.length;
  return (
    <Notice
      title={read.data.more ? t("More than {n} things are held up", { n }) : plural(n, { one: "{n} thing is held up", other: "{n} things are held up" })}
      state="error"
    >
      <p>{t("They should have followed from something that happened, and failed. Everything else goes on. Each is tried again every minute. If they stay, the server prints why.")}</p>
      <ul className="held-up">
        {read.data.items.slice(0, 5).map((x) => (
          <li key={`${x.part} ${x.event} ${x.object ?? ""} ${x.at}`}>
            <Tag>{x.part}</Tag> {t(events[x.event] ?? x.event)} {x.object && <Reference subject={x.object} />} <Time at={x.at} />
          </li>
        ))}
      </ul>
    </Notice>
  );
}

const models: Record<string, string> = { Tickets: t("Tickets"), MergeQueue: t("Merge queues"), Workflows: t("Runs of workflows") };

/** Whether what happened here is allowed by the models that Plumbline was checked with (G1 to G5). */
function Models() {
  const read = useRead("conformance.get", {});
  const all = read.data?.models.filter((m) => m.allowed + m.not_allowed > 0) ?? [];
  if (!read.data || all.length === 0) return null;
  const wrong = all.reduce((n, m) => n + m.not_allowed, 0);
  const covered = all.map((m) => (
    <p key={m.model} className="muted small">
      <strong>{models[m.model] ?? m.model}</strong>: {plural(m.allowed, { one: "{n} step allowed.", other: "{n} steps allowed." })}{" "}
      {m.unknown + m.too_large > 0 && plural(m.unknown + m.too_large, { one: "{n} more could not be judged.", other: "{n} more could not be judged." })}{" "}
      {fromServer(m.covers)}
    </p>
  ));
  if (wrong === 0)
    return (
      <details className="folded model-check">
        <summary>
          <StatusMark mark="done" tone="good">
            {t("Plumbline kept its own rules: its models allow every step")}
          </StatusMark>
        </summary>
        {covered}
      </details>
    );
  return (
    <Notice title={plural(wrong, { one: "Plumbline broke its own rules {n} time", other: "Plumbline broke its own rules {n} times" })} state="error">
      <p>{t("The models that Plumbline was checked with do not allow these steps. That is a mistake in Plumbline and not something a person did. Look at whether everything is as it should be there, and report it with the position and the version.")}</p>
      <ul className="held-up">
        {read.data.items.slice(0, 5).map((x) => (
          <li key={`${x.model} ${x.seq} ${x.subject} ${x.step}`}>
            <Reference subject={x.subject} /> <Tag>{x.step}</Tag> <Time at={x.at} />{" "}
            <span className="muted small">{t("Position {seq}, version {version}", { seq: x.seq, version: x.version })}</span>
          </li>
        ))}
      </ul>
      {covered}
    </Notice>
  );
}

function Audit() {
  const [asked, setAsked] = useState<Asked>({});
  const [saving, setSaving] = useState(false);
  const input = { ...asked, limit: 50 };
  // The server reads only so much of the log for one page, so that one may be short, or empty, with more behind it.
  const { first, pages, busy, more } = useBack("access.audit", input, (page) => (page.next ? { ...input, before: page.next } : undefined));
  const entries = pages.flatMap((page) => page.entries);
  const members = useMembers();
  const day = (text: FormDataEntryValue | null, after = 0) => (text ? new Date(`${String(text)}T00:00`).getTime() + after : undefined);
  const change = (e: FormEvent<HTMLFormElement>) => {
    const form = new FormData(e.currentTarget);
    const [since, until] = [day(form.get("since")), day(form.get("until"), 86_400_000)];
    const [event, object] = [String(form.get("event")), String(form.get("object")).trim()];
    setAsked({ ...(asked.member ? { member: asked.member } : {}), ...(event ? { event } : {}), ...(object ? { object } : {}), ...(since ? { since } : {}), ...(until ? { until } : {}) });
  };
  return (
    <>
      <HeldUp />
      <Models />
      <form className="filters" aria-label={t("Which entries")} onChange={change} onSubmit={(e) => e.preventDefault()}>
        <SelectField
          name="event"
          label={t("What happened")}
          options={[{ value: "", name: t("Anything") }, ...kinds.map((k) => ({ value: k, name: t(events[k] ?? k) }))]}
        />
        <div>
          <Picker
            label={t("By")}
            options={[{ value: "", name: t("Anyone") }, ...[...members.values()].map((m) => ({ value: m.id, name: m.name }))]}
            placeholder={asked.member ? (members.get(asked.member)?.name ?? "") : t("Anyone")}
            onPick={(member) => setAsked(({ member: _, ...rest }) => (member ? { ...rest, member } : rest))}
          />
        </div>
        <TextField name="object" label={t("On")} mono />
        <TextField name="since" label={t("From")} type="date" />
        <TextField name="until" label={t("To")} type="date" />
      </form>
      <Loaded
        read={first}
        empty={() =>
          entries.length === 0 &&
          !more && (
            <Notice title={t("Nothing fits")}>
              <p>{t("Nothing like this has happened. Look at a longer time, or for anything by anyone.")}</p>
            </Notice>
          )
        }
      >
        {() => (
          <>
            <div className="audit-head">
              {pages.every((page) => page.intact) ? (
                <StatusMark mark="done" tone="good">
                  {t("Unaltered: every entry matches the one before it")}
                </StatusMark>
              ) : (
                <StatusMark mark="warn" tone="bad">
                  {t("Altered: an entry does not match the one before it")}
                </StatusMark>
              )}
              <button
                type="button"
                className="button"
                aria-busy={saving}
                onClick={() => {
                  setSaving(true);
                  void download(asked)
                    .catch((e: Refused) => toast({ text: e.message, problem: true }))
                    .finally(() => setSaving(false));
                }}
              >
                <Download aria-hidden="true" />
                {t("Download")}
              </button>
            </div>
            <ol className="audit">
              {entries.map((x) => (
                <Entry key={x.seq} entry={x} />
              ))}
            </ol>
            {more && <More next={String(entries.length)} busy={busy} onMore={more} />}
          </>
        )}
      </Loaded>
    </>
  );
}

const pages: Record<string, () => ReactNode> = { "": General, "signing-in": SigningIn, reviews: Reviews, audit: Audit };
export function Organization() {
  const [, , at = "", id] = useLocation().pathname.split("/");
  const Shown = pages[at] ?? General;
  if (at === "reviews" && id) return <Review key={id} id={id} />;
  return (
    <Page
      title={t("Organization")}
      tabs={
        <Tabs
          label={t("Settings")}
          at={at ? `/organization/${at}` : "/organization"}
          tabs={[
            { to: "/organization", name: t("General") },
            { to: "/organization/signing-in", name: t("Signing in") },
            { to: "/organization/reviews", name: t("Access reviews") },
            { to: "/organization/audit", name: t("Audit log") },
          ]}
        />
      }
    >
      <Shown />
    </Page>
  );
}
