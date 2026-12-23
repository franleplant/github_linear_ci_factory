import { encode } from "uqr";
import { useEffect, useState } from "react";
import { type Refused, auth } from "../api/client";
import { t } from "../text";
import { RefusalText, TextField } from "../ui";
import { Copyable } from "../ui/secret";
import { Step } from "./Step";

export function CodeField(p: { label: string; hint?: string }) {
  return <TextField name="code" label={p.label} {...(p.hint ? { hint: p.hint } : {})} required autoFocus autoComplete="one-time-code" mono />;
}

/** Signs in with a password, and then a code from the app that goes with it. */
export function PasswordSteps(p: { email?: string; onDone: () => void; onBack?: () => void }) {
  const [right, setRight] = useState(false);
  if (right)
    return (
      <Step
        key="code"
        title={t("Enter the code")}
        about={t("Open your authenticator app and copy the six digits for Plumbline.")}
        submit={t("Continue")}
        onSubmit={(form) => auth("password/code", { code: String(form.get("code")) }).then(p.onDone)}
        onBack={() => setRight(false)}
      >
        <CodeField label={t("Code from your app")} />
      </Step>
    );
  return (
    <Step
      key="password"
      title={t("Use a password")}
      submit={t("Continue")}
      onSubmit={(form) => auth("password", { email: String(form.get("email")), password: String(form.get("password")) }).then(() => setRight(true))}
      onBack={p.onBack}
    >
      <TextField name="email" label={t("Email address")} type="email" required autoFocus={!p.email} autoComplete="username" {...(p.email ? { defaultValue: p.email } : {})} />
      <TextField name="password" label={t("Password")} type="password" required autoFocus={Boolean(p.email)} autoComplete="current-password" />
    </Step>
  );
}

/** A square code for a camera, drawn in ink on paper whatever the theme, because cameras need that. */
function Square(p: { text: string; label: string }) {
  const { data, size } = encode(p.text, { border: 2 });
  const path = data.flatMap((row, y) => row.flatMap((on, x) => (on ? [`M${x} ${y}h1v1h-1z`] : []))).join("");
  return (
    <svg className="square-code" viewBox={`0 0 ${size} ${size}`} role="img" aria-label={p.label} shapeRendering="crispEdges">
      <path d={path} />
    </svg>
  );
}

/** Sets a password, together with an app that gives codes. Resolves to the recovery code, for a new account. */
export function NewPasswordStep(p: { name?: string; onDone: (recovery: string | undefined) => void; onBack?: () => void }) {
  const [app, setApp] = useState<{ secret: string; address: string }>();
  const [error, setError] = useState<Refused | null>(null);
  useEffect(() => {
    let here = true;
    auth("password/new", {}).then(
      (a) => here && setApp(a),
      (e: Refused) => here && setError(e),
    );
    return () => {
      here = false;
    };
  }, []);
  if (!app) return <RefusalText error={error} />;
  return (
    <Step
      title={t("Choose a password")}
      about={t("A password alone can be stolen, so it always goes with a code from an app on your phone.")}
      submit={t("Set password")}
      onSubmit={(form) =>
        auth("password/set", { ...(p.name ? { name: p.name } : {}), password: String(form.get("password")), code: String(form.get("code")) }).then((r) => p.onDone(r.recovery_code))
      }
      onBack={p.onBack}
    >
      <TextField name="password" label={t("New password")} hint={t("At least 10 characters. A few unrelated words are good.")} type="password" required autoFocus autoComplete="new-password" />
      <div className="field">
        <span className="label">{t("Scan this with an authenticator app")}</span>
        <Square text={app.address} label={t("Code to scan with an authenticator app")} />
      </div>
      <Copyable label={t("Or type this into the app")} value={app.secret.match(/.{1,4}/g)?.join(" ") ?? ""} />
      <TextField name="code" label={t("Code the app shows now")} required autoComplete="one-time-code" mono />
    </Step>
  );
}
