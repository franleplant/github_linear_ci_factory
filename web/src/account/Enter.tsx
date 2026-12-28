// Every way in: signing in, signing up, and getting an account back.
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { type Refusal, auth, lastOrg, org, singleSignOn } from "../api/client";
import { PlumbMark } from "../shell/Mark";
import { fullTime, rich, t } from "../text";
import { TextField } from "../ui";
import { Copyable } from "../ui/secret";
import { CodeField, NewPasswordStep, PasswordSteps } from "./password";
import { makePasskey } from "./passkeys";
import { PasskeyStep, Step, keyIcon } from "./Step";

type At =
  /** `invited`: they came with an invitation, and most who do have no account yet. */
  | { step: "start" | "invited" | "password" | "provider" }
  /** `why` they show their address: to begin, or because they lost their way in. */
  | { step: "email"; why: "new" | "lost" }
  | { step: "code"; why: "new" | "lost"; email: string }
  | { step: "new"; email: string; name?: string }
  | { step: "new-password"; email: string; name?: string }
  | { step: "known"; email: string }
  | { step: "lost"; email: string }
  | { step: "waiting"; ready: number }
  | { step: "kept"; code: string };

/** The address of single sign-on that a refusal gave, if that is what the organization wants. */
export function providerIn(refusal: Refusal | undefined): string | undefined {
  const detail = refusal?.detail as { single_sign_on?: string } | undefined;
  return detail?.single_sign_on;
}

export function Enter(p: {
  title?: string;
  /** Why they have to, where that is not plain. */
  about?: string;
  /** The organization wants its own provider. */
  provider?: string | undefined;
  /** They came with an invitation, sent to this address if one is known. */
  invited?: { email: string } | undefined;
  onDone: () => void;
}) {
  const [at, setAt] = useState<At>({ step: p.invited ? "invited" : "start" });
  const start = () => setAt({ step: p.invited ? "invited" : "start" });
  return (
    <main className="gate">
      <div className="ways">
        <PlumbMark swinging={false} />
        <Ways {...p} at={at} go={setAt} start={start} />
      </div>
    </main>
  );
}

/** Which button was pressed. */
const WAY = "way";
const here = (): string => location.pathname + location.search + location.hash;

function Ways(p: Parameters<typeof Enter>[0] & { at: At; go: (at: At) => void; start: () => void }) {
  const { at, go, start, onDone } = p;
  const plumbline = useQuery({ queryKey: ["start"], queryFn: () => auth("start", {}), retry: false });
  const made = (code: string | undefined) => (code ? go({ step: "kept", code }) : onDone());
  const sendCode = async (form: FormData, why: "new" | "lost") => {
    const email = String(form.get("email")).trim();
    await auth("email", { email });
    go({ step: "code", why, email });
  };
  switch (at.step) {
    case "start":
      if (p.provider)
        return (
          <div className="step">
            <h1>{t("Sign in to {name}", { name: org() })}</h1>
            <p className="muted">{t("This organization asks its members to sign in through its own identity provider.")}</p>
            <a className="button primary" href={singleSignOn(org(), here())}>
              {t("Continue to the provider")}
            </a>
            <p className="muted small">{t("You come back here afterwards.")}</p>
          </div>
        );
      if (plumbline.isPending) return null;
      if (plumbline.data?.new)
        return (
          <div className="step">
            <h1>{t("Set up Plumbline")}</h1>
            <p className="muted">{t("Nobody uses this Plumbline yet. Create your account, and then your organization. You own it, and can invite others.")}</p>
            <button type="button" className="button primary" onClick={() => go({ step: "email", why: "new" })}>
              {t("Create your account")}
            </button>
          </div>
        );
      return (
        <PasskeyStep
          title={p.title ?? t("Sign in to Plumbline")}
          about={p.about}
          submit={t("Sign in with a passkey")}
          onDone={onDone}
          others={
            <>
              <div className="others">
                <button type="button" className="button" onClick={() => go({ step: "password" })}>
                  {t("Use a password")}
                </button>
                <button type="button" className="button" onClick={() => go({ step: "provider" })}>
                  {t("Use single sign-on")}
                </button>
              </div>
              <p>
                {rich("New here? {link}", {
                  link: (
                    <button key="new" type="button" className="link" onClick={() => (p.invited ? start() : go({ step: "email", why: "new" }))}>
                      {t("Create an account")}
                    </button>
                  ),
                })}
              </p>
              <p className="small muted">
                <button type="button" className="link" onClick={() => go({ step: "email", why: "lost" })}>
                  {t("I cannot sign in")}
                </button>
                <a className="link" href="/help/">{t("Read the documentation")}</a>
              </p>
            </>
          }
        />
      );
    case "invited":
      return (
        <Step
          key="invited"
          title={p.title ?? t("You are invited")}
          about={p.about ?? t("Show that this address is yours, say your name, and you are in.")}
          submit={t("Send me a code")}
          onSubmit={(form) => sendCode(form, "new")}
          others={
            <p>
              {rich("Do you use Plumbline already? {link}", {
                link: (
                  <button key="in" type="button" className="link" onClick={() => go({ step: "start" })}>
                    {t("Sign in")}
                  </button>
                ),
              })}
            </p>
          }
        >
          <TextField name="email" label={t("Email address")} type="email" required autoFocus={!p.invited?.email} autoComplete="email" defaultValue={p.invited?.email ?? ""} />
        </Step>
      );
    case "password":
      return <PasswordSteps onDone={onDone} onBack={start} />;
    case "provider":
      return (
        <Step
          key="provider"
          title={t("Use single sign-on")}
          about={t("For organizations that have their own identity provider, such as Okta or Google.")}
          submit={t("Continue to the provider")}
          onSubmit={(form) => {
            const name = String(form.get("org")).trim();
            location.assign(singleSignOn(name, name === org() ? here() : `/${name}/`));
            return new Promise(() => undefined);
          }}
          onBack={start}
        >
          <TextField name="org" label={t("Organization")} hint={t("As in its address: acme in plumbline.example/acme.")} required autoFocus defaultValue={org() || lastOrg()} />
        </Step>
      );
    case "email":
      return (
        <Step
          key="email"
          title={at.why === "new" ? t("Create an account") : t("Get back into your account")}
          about={at.why === "new" ? t("One account opens every organization you belong to.") : t("First show that your email address is yours.")}
          submit={t("Send me a code")}
          onSubmit={(form) => sendCode(form, at.why)}
          onBack={start}
        >
          <TextField name="email" label={t("Email address")} type="email" required autoFocus autoComplete="email" />
        </Step>
      );
    case "code":
      return (
        <Step
          key="code"
          title={plumbline.data?.prints_mail ? t("Look where Plumbline runs") : t("Look at your email")}
          about={
            plumbline.data?.prints_mail
              ? t("This Plumbline has no mail server yet, so it prints its emails in the terminal or log it runs in. The code is there.")
              : rich("Six digits are on their way to {email}.", { email: <bdi key="email">{at.email}</bdi> })
          }
          submit={t("Continue")}
          onSubmit={async (form) => {
            const { account } = await auth("email/check", { code: String(form.get("code")) });
            go({ step: !account ? "new" : at.why === "lost" ? "lost" : "known", email: at.email });
          }}
          onBack={() => (p.invited && at.why === "new" ? start() : go({ step: "email", why: at.why }))}
        >
          <CodeField label={t("Code from the email")} />
        </Step>
      );
    case "new":
      return (
        <Step
          key="new"
          title={t("What is your name?")}
          about={t("Then your device makes a passkey: you sign in with your fingerprint, your face or its PIN, and there is nothing to remember or to steal.")}
          submit={t("Create a passkey")}
          icon={keyIcon}
          onSubmit={async (form) => {
            const name = String(form.get("name")).trim();
            if (form.get(WAY) === "password") return go({ step: "new-password", email: at.email, name });
            made(await makePasskey({ address: at.email, name, isNew: true }));
          }}
          others={
            <button type="submit" className="button" name={WAY} value="password">
              {t("Use a password instead")}
            </button>
          }
          onBack={start}
        >
          <TextField name="name" label={t("Name")} hint={t("As others see you. You can change it later.")} required autoFocus autoComplete="name" maxLength={100} {...(at.name ? { defaultValue: at.name } : {})} />
        </Step>
      );
    case "new-password":
      return <NewPasswordStep {...(at.name ? { name: at.name } : {})} onDone={made} onBack={() => go({ ...at, step: at.name ? "new" : "lost" })} />;
    case "known":
      return (
        <PasskeyStep
          title={t("You already have an account")}
          about={rich("{email} belongs to one. Sign in to it.", { email: <bdi key="email">{at.email}</bdi> })}
          onDone={onDone}
          others={
            <div className="others">
              <button type="button" className="button" onClick={() => go({ step: "password" })}>
                {t("Use a password")}
              </button>
              <button type="button" className="button" onClick={() => go({ step: "lost", email: at.email })}>
                {t("I cannot use either")}
              </button>
            </div>
          }
          onBack={start}
        />
      );
    case "lost":
      return <Lost email={at.email} go={go} onBack={start} />;
    case "waiting":
      return (
        <div className="step">
          <h1>{t("Come back later")}</h1>
          <p>{t("Without the recovery code you have to wait, so that nobody who reads your email can take your account. Come back here after this time and show your address again:")}</p>
          <p>
            <strong>{fullTime(at.ready)}</strong>
          </p>
          <p className="muted">{t("We have sent you an email about it. If you are still signed in somewhere, you can stop this there.")}</p>
          <button type="button" className="button" onClick={start}>
            {t("Back to signing in")}
          </button>
        </div>
      );
    case "kept":
      return <KeepCode code={at.code} onDone={onDone} />;
  }
}

function Lost(p: { email: string; go: (at: At) => void; onBack: () => void }) {
  const [ready, setReady] = useState(false);
  const { email, go } = p;
  if (ready)
    return (
      <Step
        key="ready"
        title={t("Choose a new way in")}
        about={t("Your old passkeys and password stop working, and every device is signed out.")}
        submit={t("Create a passkey")}
        icon={keyIcon}
        onSubmit={async () => {
          const code = await makePasskey({ address: email, name: email, isNew: false });
          go({ step: "kept", code: code ?? "" });
        }}
        others={
          <button type="button" className="button" onClick={() => go({ step: "new-password", email })}>
            {t("Use a password instead")}
          </button>
        }
      />
    );
  return (
    <Step
      key="lost"
      title={t("Enter your recovery code")}
      about={t("You were given it when you created your account. It has 20 letters and digits.")}
      submit={t("Continue")}
      onSubmit={(form) => auth("recover", { code: String(form.get("code")) }).then(() => setReady(true))}
      others={
        <NoCode
          onAnswer={(a) => {
            if (a.ready) setReady(true);
            else go({ step: "waiting", ready: a.at ?? 0 });
          }}
        />
      }
      onBack={p.onBack}
    >
      <TextField name="code" label={t("Recovery code")} required autoFocus mono />
    </Step>
  );
}
function NoCode(p: { onAnswer: (a: { ready: boolean; at?: number }) => void }) {
  const [problem, setProblem] = useState("");
  return (
    <>
      <button type="button" className="button" onClick={() => void auth("recover", {}).then(p.onAnswer, (e: Error) => setProblem(e.message))}>
        {t("I do not have it")}
      </button>
      {problem && (
        <p className="refusal" role="alert">
          {problem}
        </p>
      )}
    </>
  );
}

/** Shown once, for a new account or a new code. */
export function KeepCode(p: { code: string; onDone: () => void }) {
  return (
    <div className="step">
      <h1>{t("Keep this recovery code")}</h1>
      <p className="muted">{t("It gives you your account back if you lose your devices. Write it down, or keep it where you keep other papers. It is not shown again.")}</p>
      <Copyable label={t("Recovery code")} value={p.code} />
      <button type="button" className="button primary" onClick={p.onDone}>
        {t("I have kept it")}
      </button>
    </div>
  );
}
