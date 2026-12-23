import { type ReactNode, useEffect, useRef, useState } from "react";
import { org, signOut, singleSignOn, useRead, whenPersonNeeded } from "../api/client";
import { t } from "../text";
import { Dialog, Loaded } from "../ui";
import { PasswordSteps } from "./password";
import { PasskeyStep } from "./Step";

/**
 * Some actions need the person, and not only a browser they left open (ACC-11). Whatever asked for
 * one waits until they have shown that it is them, and then goes on by itself.
 */
export function ConfirmPerson() {
  const [open, setOpen] = useState(false);
  const waiting = useRef<((done: boolean) => void)[]>([]);
  useEffect(
    () =>
      whenPersonNeeded(() => {
        setOpen(true);
        return new Promise((resolve) => waiting.current.push(resolve));
      }),
    [],
  );
  const end = (done: boolean) => {
    setOpen(false);
    for (const go of waiting.current.splice(0)) go(done);
  };
  return (
    <Dialog open={open} label={t("Confirm that it is you")} onClose={() => end(false)}>
      <div className="dialog-body">{open && <Ways onDone={() => end(true)} />}</div>
    </Dialog>
  );
}

function Provider(p: { name: string }) {
  const here = location.pathname + location.search + location.hash;
  return (
    <div className="step">
      <p>{t("Sign in to your identity provider once more. You come back here, and can then do this.")}</p>
      <a className="button primary" href={singleSignOn(p.name, here, true)}>
        {t("Continue to the provider")}
      </a>
    </div>
  );
}

function Ways(p: { onDone: () => void }) {
  const devices = useRead("account.devices", {});
  const me = useRead("account.me", {});
  const [password, setPassword] = useState(false);
  // An organization's word for who someone is opens nothing but that organization.
  if (me.error?.refusal.code === "forbidden") return <Provider name={org()} />;
  const token: ReactNode = (
    <div className="step">
      <p>{t("You signed in with an access token, and this needs you in person. Sign out, and sign in with your own account.")}</p>
      <button type="button" className="button primary" onClick={() => void signOut().then(() => location.reload())}>
        {t("Sign out")}
      </button>
    </div>
  );
  if (me.error?.refusal.code === "conflict") return token;
  return (
    <Loaded read={me}>
      {(account) => {
        if (devices.data && !devices.data.some((d) => d.this)) return token;
        const other = account.password && (
          <button type="button" className="button" onClick={() => setPassword(true)}>
            {t("Use a password")}
          </button>
        );
        const email = account.emails[0];
        if (password || (account.passkeys.length === 0 && account.password))
          return <PasswordSteps {...(email ? { email } : {})} onDone={p.onDone} />;
        if (account.passkeys.length === 0 && account.made_by) return <Provider name={account.made_by} />;
        return <PasskeyStep about={t("This matters enough to be sure that it is you, and not only your browser.")} onDone={p.onDone} others={other} />;
      }}
    </Loaded>
  );
}
