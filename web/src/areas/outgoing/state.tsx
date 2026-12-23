import type { AddressView, Delivery } from "../../api/ops.gen";
import { t } from "../../text";
import { type Mark, StatusMark, type Tone } from "../../ui";

export function AddressState(p: { address: Pick<AddressView, "active" | "problem"> }) {
  if (p.address.active)
    return (
      <StatusMark mark="done" tone="good">
        {t("Sending")}
      </StatusMark>
    );
  if (p.address.problem)
    return (
      <StatusMark mark="failed" tone="bad">
        {t("Stopped by Plumbline")}
      </StatusMark>
    );
  return <StatusMark mark="paused">{t("Stopped")}</StatusMark>;
}

export function DeliveryState(p: { delivery: Pick<Delivery, "state" | "failures"> }) {
  const { state, failures } = p.delivery;
  const all: Record<Delivery["state"], { mark: Mark; tone: Tone; name: string }> = {
    delivered: { mark: "done", tone: "good", name: t("Arrived") },
    waiting: failures > 0 ? { mark: "warn", tone: "wait", name: t("Trying again") } : { mark: "half", tone: "active", name: t("Being sent") },
    failed: { mark: "failed", tone: "bad", name: t("Did not arrive") },
  };
  const { mark, tone, name } = all[state];
  return (
    <StatusMark mark={mark} tone={tone}>
      {name}
    </StatusMark>
  );
}
