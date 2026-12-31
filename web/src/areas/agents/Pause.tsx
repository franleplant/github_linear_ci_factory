// Stopping one agent until a person lets it go on.
import { Pause } from "lucide-react";
import { t } from "../../text";
import { FormButton, TextField } from "../../ui";

/** `because` is what the reason begins with, for someone who comes from what went wrong. */
export function PauseAgent(p: { agent: string; elsewhere?: boolean; name?: string; because?: string }) {
  return (
    <FormButton op="agents.pause" icon={<Pause aria-hidden="true" />} label={p.name ? t("Pause {name}", { name: p.name }) : t("Pause")} submit={t("Pause")} input={(form) => ({ agent: p.agent, why: String(form.get("why")) })}>
      <p>{p.elsewhere ? t("It can do nothing here until you let it go on. Its own program does not stop.") : t("It starts nothing new, and its runs wait. So does all that it added. Their machines hold still for up to two hours. After that, what was not pushed is gone.")}</p>
      <TextField name="why" label={t("Why")} hint={t("Whoever wonders why it does nothing reads it.")} rows={2} required autoFocus {...(p.because !== undefined && { defaultValue: p.because })} />
    </FormButton>
  );
}
