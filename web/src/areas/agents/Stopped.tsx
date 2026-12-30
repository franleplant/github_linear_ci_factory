// What to do about a connected service that agents cannot use, while their work waits for it (FAC-19).
import type { ReactNode } from "react";
import { useRead } from "../../api/client";
import type { ServiceStop } from "../../api/ops.gen";
import { fromServer, t } from "../../text";
import { Act, FormButton, TextField } from "../../ui";

/** A new key, or another try, and in both cases the way on without it. */
export function ServiceNeed(p: { connection: string; cause: ServiceStop; children?: ReactNode }) {
  const which = { connection: p.connection };
  const kind = useRead("connections.get", which).data?.connection.service;
  const about = useRead("connections.services", {}).data?.items.find((s) => s.id === kind)?.key;
  return (
    <div className="actions">
      {p.cause === "key" ? (
        <FormButton op="connections.connect" label={t("Enter a new key")} submit={t("Save")} primary input={(form) => ({ ...which, key: String(form.get("key") ?? "").trim() })}>
          <TextField name="key" type="password" mono label={t("Key")} {...(about ? { hint: fromServer(about) } : {})} required autoFocus />
        </FormButton>
      ) : (
        <Act op="connections.try_again" input={which} label={t("Try it now")} primary done={t("One of the tasks tries it now.")} />
      )}
      <Act op="connections.go_without" input={which} label={t("Go on without it")} done={t("They go on without it.")} />
      {p.children}
    </div>
  );
}
