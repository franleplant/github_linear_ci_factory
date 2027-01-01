// Stopping one agent until a person lets it go on.
import { Pause } from "lucide-react";
import { Link } from "react-router";
import { useRead } from "../../api/client";
import { rich, t } from "../../text";
import { Act, FormButton, TextField, Who } from "../../ui";

/** `because` is what the reason begins with, for someone who comes from what went wrong. */
export function PauseAgent(p: { agent: string; elsewhere?: boolean; name?: string; because?: string }) {
  return (
    <FormButton op="agents.pause" icon={<Pause aria-hidden="true" />} label={p.name ? t("Pause {name}", { name: p.name }) : t("Pause")} submit={t("Pause")} input={(form) => ({ agent: p.agent, why: String(form.get("why")) })}>
      <p>{p.elsewhere ? t("It can do nothing here until you let it go on. Its own program does not stop.") : t("It starts nothing new, and its runs wait. So does all that it added. Their machines hold still for up to two hours. After that, what was not pushed is gone.")}</p>
      <TextField name="why" label={t("Why")} hint={t("Whoever wonders why it does nothing reads it.")} rows={2} required autoFocus {...(p.because !== undefined && { defaultValue: p.because })} />
    </FormButton>
  );
}

/** It could do what nobody else can. Whoever may lets it go on here, if a person paused it. */
export function CanButPaused(p: { agent: string }) {
  const x = useRead("agents.get", { agent: p.agent }).data;
  return (
    <>
      <p>{rich("{who} can do this, but is paused", { who: <Who key="who" id={p.agent} /> })}</p>
      {x?.can_pause && x.holds.some((h) => h.cause.startsWith("hand:")) ? <Act op="agents.resume" input={{ agent: p.agent }} /> : <Link to={`/agents/a/${p.agent}`}>{t("See why")}</Link>}
    </>
  );
}
