import { ArrowLeft, KeyRound } from "lucide-react";
import { type FormEvent, type ReactNode, useState } from "react";
import type { Refused } from "../api/client";
import { t } from "../text";
import { RefusalText } from "../ui";
import { givePasskey } from "./passkeys";

/** One thing asked at a time, on the way in. What is wrong with an answer is said below it. */
export function Step(p: {
  title?: string;
  about?: ReactNode;
  submit: string;
  icon?: ReactNode;
  onSubmit: (form: FormData) => Promise<unknown>;
  onBack?: (() => void) | undefined;
  children?: ReactNode;
  /** Other ways to go on, below the button. */
  others?: ReactNode;
}) {
  const [error, setError] = useState<Refused | null>(null);
  const [busy, setBusy] = useState(false);
  const submit = async (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    if (busy) return;
    // With the button that was pressed, if it says something.
    const form = new FormData(e.currentTarget, (e.nativeEvent as SubmitEvent).submitter);
    setBusy(true);
    setError(null);
    try {
      await p.onSubmit(form);
    } catch (e) {
      setError(e as Refused);
    }
    setBusy(false);
  };
  return (
    <form className="step" onSubmit={(e) => void submit(e)}>
      {p.title && <h1>{p.title}</h1>}
      {p.about && <p className="muted">{p.about}</p>}
      {p.children}
      <RefusalText error={error} />
      <button type="submit" className="button primary" aria-busy={busy}>
        {p.icon}
        {p.submit}
      </button>
      {p.others}
      {p.onBack && (
        <button type="button" className="button quiet" onClick={p.onBack}>
          <ArrowLeft aria-hidden="true" className="flip" />
          {t("Back")}
        </button>
      )}
    </form>
  );
}

export const keyIcon = <KeyRound aria-hidden="true" />;

/** The one-press way in. */
export function PasskeyStep(p: { title?: string; about?: ReactNode; submit?: string; onDone: () => void; others?: ReactNode; onBack?: () => void }) {
  return (
    <Step
      {...(p.title ? { title: p.title } : {})}
      about={p.about}
      submit={p.submit ?? t("Use a passkey")}
      icon={keyIcon}
      onSubmit={() => givePasskey().then(p.onDone)}
      others={p.others}
      onBack={p.onBack}
    />
  );
}
