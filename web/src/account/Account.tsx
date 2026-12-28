import { useQueryClient } from "@tanstack/react-query";
import { Building2, KeyRound, Laptop, Mail, Plus } from "lucide-react";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { useLocation } from "react-router";
import { auth, useRead } from "../api/client";
import type { Ops } from "../api/ops.gen";
import { fullTime, list, t } from "../text";
import { Act, Dialog, Form, FormButton, Loaded, Notice, Page, Part, Row, Rows, Section, StatusMark, Tabs, Tag, TextField, Time } from "../ui";
import { useSecret, writtenSecret } from "../ui/secret";
import { KeepCode } from "./Enter";
import { CodeField, NewPasswordStep } from "./password";
import { deviceName, makePasskey } from "./passkeys";
import { PasskeyStep, Step, keyIcon } from "./Step";

type Mine = { account: Ops["account.me"]["output"] };

/** Reads again after a while, for what is being worked on in the background. */
export function useAgain(ms: number, on: boolean): void {
  const client = useQueryClient();
  useEffect(() => {
    if (!on) return;
    const timer = setInterval(() => void client.invalidateQueries(), ms);
    return () => clearInterval(timer);
  }, [client, ms, on]);
}

function Personal(p: Mine & { title: string; actions?: ReactNode; children: ReactNode }) {
  const at = useLocation().pathname.replace(/\/$/, "");
  const { recovering, deletion } = p.account;
  const leaving = deletion === "started";
  useAgain(600, leaving);
  return (
    <Page
      title={p.title}
      actions={p.actions}
      tabs={
        <Tabs
          label={t("Your account")}
          at={at}
          tabs={[
            { to: "/account", name: t("Organizations") },
            { to: "/account/you", name: t("You") },
            { to: "/account/signing-in", name: t("Signing in") },
            { to: "/account/devices", name: t("Devices") },
          ]}
        />
      }
    >
      {recovering && (
        <div className="notice boxed" role="alert">
          <strong>{t("Someone asked to get your account back")}</strong>
          <p>{t("They can read your email, and get your account on {when}. If this was not you, stop it now.", { when: fullTime(recovering) })}</p>
          <Act op="account.cancel_recovery" input={{}} primary done={t("Recovery stopped")} />
        </div>
      )}
      {leaving ? (
        <Notice title={t("Your account is being deleted")}>
          <p>{t("You are leaving every organization. This takes a moment.")}</p>
        </Notice>
      ) : (
        p.children
      )}
    </Page>
  );
}

const handleFrom = (name: string): string =>
  name
    .normalize("NFKD")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^[^a-z]+|-+$/g, "")
    .slice(0, 40);

/** What it is called. Its address comes from that, and few want another. */
function NameOrganization() {
  const [name, setName] = useState("");
  return (
    <>
      <TextField name="name" label={t("Name")} hint={t("Such as that of your company or team.")} required autoFocus maxLength={100} onChange={setName} />
      <Part title={t("Name in addresses")} now={handleFrom(name) || t("Made from the name")}>
        <TextField name="handle" label={t("Name in addresses")} tell={t("Lower-case letters, digits and dashes. Made from the name if you leave it out. It cannot be changed.")} pattern="[a-z][a-z0-9\-]{0,39}" mono />
      </Part>
    </>
  );
}

export function Organizations(p: Mine) {
  const all = useRead("account.organizations", {});
  const working = all.data?.waiting.some((w) => !w.refused) ?? false;
  useAgain(600, working);
  // Whoever creates one wants to be in it as soon as it is there.
  const wanted = useRef("");
  const [made, setMade] = useState("");
  const there = made !== "" && (all.data?.organizations.some((o) => o.org === made) ?? false);
  useEffect(() => {
    if (there) location.assign(`/${encodeURIComponent(made)}/`);
  }, [there, made]);
  const form = {
    op: "account.create_organization" as const,
    submit: t("Create organization"),
    input: (form: FormData) => {
      const name = String(form.get("name"));
      wanted.current = String(form.get("handle")).trim() || handleFrom(name);
      return { name, handle: wanted.current };
    },
    onDone: () => setMade(wanted.current),
  };
  const none = all.data !== undefined && all.data.organizations.length + all.data.waiting.length === 0;
  const create = !none && made === "" && (
    <FormButton {...form} primary icon={<Plus aria-hidden="true" />}>
      <NameOrganization />
    </FormButton>
  );
  return (
    <Personal {...p} title={t("Your organizations")} actions={create}>
      <Loaded
        read={all}
        empty={(v) =>
          v.organizations.length + v.waiting.length === 0 && (
            <section className="first-organization" aria-label={t("Create your organization")}>
              <h2>{t("Create your organization")}</h2>
              <p className="muted">{t("For your team or for yourself. If someone invited you, open the link in their invitation instead.")}</p>
              <Form {...form}>
                <NameOrganization />
              </Form>
            </section>
          )
        }
      >
        {(v) => (
          <Rows label={t("Your organizations")}>
            {v.organizations.map((o) =>
              o.restorable_until ? (
                <Row
                  key={o.org}
                  lead={<Building2 aria-hidden="true" />}
                  title={o.name}
                  meta={<>{t("Being deleted. An owner can restore it until")} <Time at={o.restorable_until} /></>}
                  actions={<Act op="account.restore_organization" input={{ org: o.org }} label={t("Restore")} />}
                />
              ) : (
                <li key={o.org} className="row">
                  <Building2 aria-hidden="true" />
                  {/* Another part of the web app, with its own addresses. */}
                  <a className="row-main" href={`/${encodeURIComponent(o.org)}/`}>
                    <span className="name" dir="auto">
                      {o.name}
                    </span>
                  </a>
                  <span className="row-end mono muted">{o.org}</span>
                </li>
              ),
            )}
            {v.waiting.map((w) => (
              <Row
                key={w.org}
                lead={<Building2 aria-hidden="true" />}
                title={w.org}
                {...(w.refused ? { meta: w.refused } : {})}
                status={
                  w.refused ? (
                    <StatusMark mark="failed" tone="bad">
                      {t("Did not work")}
                    </StatusMark>
                  ) : (
                    <StatusMark mark="half" tone="active">
                      {t("Being set up")}
                    </StatusMark>
                  )
                }
              />
            ))}
          </Rows>
        )}
      </Loaded>
    </Personal>
  );
}

/** Steps that are not one operation, in a dialog. */
function StepsButton(p: { label: string; icon?: ReactNode; children: (close: () => void) => ReactNode }) {
  const [open, setOpen] = useState(false);
  const client = useQueryClient();
  const close = () => {
    setOpen(false);
    void client.invalidateQueries();
  };
  return (
    <>
      <button type="button" className="button" aria-haspopup="dialog" onClick={() => setOpen(true)}>
        {p.icon}
        {p.label}
      </button>
      <Dialog open={open} label={p.label} onClose={close}>
        <div className="dialog-body">{p.children(close)}</div>
      </Dialog>
    </>
  );
}

/** Asks who it is first, if that was too long ago for changing how to sign in. */
function Sure(p: { account: Mine["account"]; children: ReactNode }) {
  const [sure, setSure] = useState<boolean>();
  useEffect(() => {
    // Asking to add a password is refused in the same cases, and changes nothing by itself.
    auth("password/new", {}).then(
      () => setSure(true),
      (e: { refusal?: { code: string } }) => setSure(e.refusal?.code !== "needs_person"),
    );
  }, []);
  if (sure === undefined) return null;
  if (sure) return <>{p.children}</>;
  return <PasskeyStep about={t("First confirm that it is you.")} onDone={() => setSure(true)} />;
}

function AddEmail(p: { onDone: () => void }) {
  const [email, setEmail] = useState("");
  if (email)
    return (
      <Step
        key="code"
        about={t("Six digits are on their way to {email}.", { email })}
        submit={t("Add address")}
        onSubmit={async (form) => {
          await auth("email/check", { code: String(form.get("code")) });
          await auth("email/add", {});
          p.onDone();
        }}
        onBack={() => setEmail("")}
      >
        <CodeField label={t("Code from the email")} />
      </Step>
    );
  return (
    <Step
      key="email"
      submit={t("Send me a code")}
      onSubmit={async (form) => {
        const typed = String(form.get("email")).trim();
        await auth("email", { email: typed });
        setEmail(typed);
      }}
    >
      <TextField name="email" label={t("Email address")} type="email" required autoFocus autoComplete="email" />
    </Step>
  );
}

export function You(p: Mine) {
  const a = p.account;
  return (
    <Personal
      {...p}
      title={a.name}
      actions={
        <FormButton op="account.edit" input={(form) => ({ name: String(form.get("name")) })} submit={t("Save")}>
          <TextField name="name" label={t("Name")} hint={t("For organizations you join from now on. In those you are in, change it on your page there.")} required autoFocus defaultValue={a.name} maxLength={100} />
        </FormButton>
      }
    >
      <Section
        title={t("Email addresses")}
        actions={
          <StepsButton label={t("Add address")} icon={<Plus aria-hidden="true" />}>
            {(close) => (
              <Sure account={a}>
                <AddEmail onDone={close} />
              </Sure>
            )}
          </StepsButton>
        }
      >
        {a.emails.length === 0 ? (
          <p className="muted">{t("None yet. Without one you cannot get your account back by yourself.")}</p>
        ) : (
          <Rows label={t("Email addresses")}>
            {a.emails.map((e) => (
              <Row key={e} lead={<Mail aria-hidden="true" />} title={e} actions={a.emails.length > 1 && <Act op="account.remove_email" input={{ email: e }} label={t("Remove")} />} />
            ))}
          </Rows>
        )}
      </Section>
      <Section title={t("Delete your account")}>
        {a.deletion && a.deletion !== "started" ? (
          <p>{t("Your account is still here, because you are the only owner of {organizations}. Make another person an owner there, or delete the organization, and then delete your account again.", { organizations: list(a.deletion.needs_owner) })}</p>
        ) : (
          <p className="muted">{t("You leave every organization, and your name is taken off what you did there. The work itself stays.")}</p>
        )}
        <Act op="account.delete" input={{}} />
      </Section>
    </Personal>
  );
}

function NewCode() {
  const { secret, hash, next } = useSecret(writtenSecret, (s) => s.replaceAll("-", ""));
  const [shown, setShown] = useState("");
  return (
    <>
      <FormButton op="account.set_recovery_code" input={() => ({ hash })} onDone={() => setShown(secret)}>
        <p>{t("The code you have now stops working.")}</p>
      </FormButton>
      <Dialog open={shown !== ""} label={t("Keep this recovery code")} onClose={() => setShown("")} alert bare>
        <div className="dialog-body">
          <KeepCode
            code={shown}
            onDone={() => {
              setShown("");
              next();
            }}
          />
        </div>
      </Dialog>
    </>
  );
}

export function SigningIn(p: Mine) {
  const a = p.account;
  const address = a.emails[0] ?? a.name;
  return (
    <Personal {...p} title={t("How you sign in")}>
      {a.made_by && a.passkeys.length === 0 && !a.password && (
        <Notice title={t("You sign in through {name}", { name: a.made_by })}>
          <p>{t("Its identity provider says who you are. Add an email address and a passkey to have an account that is yours, whatever happens there.")}</p>
        </Notice>
      )}
      <Section
        title={t("Passkeys")}
        actions={
          <StepsButton label={t("Add passkey")} icon={<Plus aria-hidden="true" />}>
            {(close) => (
              <Sure account={a}>
                <Step
                  about={t("This device, or a phone or security key beside it, makes one more passkey.")}
                  submit={t("Create a passkey")}
                  icon={keyIcon}
                  onSubmit={() => makePasskey({ address, name: a.name, isNew: false }).then(close)}
                />
              </Sure>
            )}
          </StepsButton>
        }
      >
        {a.passkeys.length === 0 ? (
          <p className="muted">{t("None yet. A passkey is quicker than a password and cannot be stolen by a false page.")}</p>
        ) : (
          <Rows label={t("Passkeys")}>
            {a.passkeys.map((k) => (
              <Row
                key={k.id}
                lead={<KeyRound aria-hidden="true" />}
                title={k.name}
                meta={
                  <>
                    {t("Last used")} <Time at={k.last_used} />
                  </>
                }
                actions={<Act op="account.remove_passkey" input={{ passkey: k.id }} label={t("Remove")} />}
              />
            ))}
          </Rows>
        )}
      </Section>
      <Section title={t("Password")}>
        <p className="muted">{a.password ? t("Set, with a code from your authenticator app.") : t("Not set. You do not need one if you have a passkey.")}</p>
        <div className="actions">
          <StepsButton label={a.password ? t("Change password") : t("Set a password")}>
            {(close) => (
              <Sure account={a}>
                <NewPasswordStep onDone={close} />
              </Sure>
            )}
          </StepsButton>
          {a.password && <Act op="account.remove_password" input={{}} />}
        </div>
      </Section>
      <Section title={t("Recovery code")}>
        <p className="muted">{a.recovery_code ? t("You have one. It gives you your account back if you lose everything else.") : t("You have none. Get one, in case you lose your devices.")}</p>
        <div className="actions">
          <NewCode />
        </div>
      </Section>
    </Personal>
  );
}

export function Devices(p: Mine) {
  const devices = useRead("account.devices", {});
  return (
    <Personal {...p} title={t("Where you are signed in")} actions={(devices.data?.length ?? 0) > 1 && <Act op="account.sign_out" input={{}} label={t("Sign out everywhere else")} />}>
      <Loaded read={devices}>
        {(all) => (
          <Rows label={t("Devices")}>
            {all.map((d) => (
              <Row
                key={d.device}
                lead={<Laptop aria-hidden="true" />}
                title={deviceName(d.name)}
                meta={
                  <>
                    {d.only && <>{t("Only for {name}", { name: d.only })} · </>}
                    {t("Last used")} <Time at={d.last_used} />
                  </>
                }
                status={d.this && <Tag tone="active">{t("This device")}</Tag>}
                actions={!d.this && <Act op="account.sign_out" input={{ device: d.device }} />}
              />
            ))}
          </Rows>
        )}
      </Loaded>
      <p className="muted small">{t("Programs that sign in with an access token are on your page in each organization.")}</p>
    </Personal>
  );
}
