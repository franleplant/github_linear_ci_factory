import { type FormEvent, useState } from "react";
import { type Refused, lastOrg, org, signIn } from "../api/client";
import { t } from "../text";
import { RefusalText, TextField } from "../ui";
import { PlumbMark } from "./Mark";

export function SignIn() {
  const [error, setError] = useState<Refused | null>(null);
  const [busy, setBusy] = useState(false);
  const submit = async (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    const form = new FormData(e.currentTarget);
    const name = String(form.get("org")).trim();
    setBusy(true);
    try {
      await signIn(name, String(form.get("token")).trim());
      // Back to the address they came for, if it was in this organization.
      if (name === org()) location.reload();
      else location.assign(`/${encodeURIComponent(name)}/`);
    } catch (e) {
      setError(e as Refused);
      setBusy(false);
    }
  };
  return (
    <main className="gate">
      <form className="form" onSubmit={(e) => void submit(e)}>
        <PlumbMark swinging={busy} />
        <h1>{t("Sign in to Plumbline")}</h1>
        <TextField name="org" label={t("Organization")} required autoComplete="organization" defaultValue={org() || lastOrg()} />
        <TextField name="token" label={t("Access token")} type="password" required autoComplete="current-password" />
        <RefusalText error={error} />
        <button type="submit" className="button primary" aria-busy={busy}>
          {t("Sign in")}
        </button>
        <p className="small">
          <a href="/help/">{t("Read the documentation")}</a>
        </p>
      </form>
    </main>
  );
}
