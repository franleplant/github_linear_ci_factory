// What to do about a connected service that agents cannot use, while their work waits for it (FAC-19).
import type { ReactNode } from "react";
import type { ServiceStop } from "../../api/ops.gen";
import { t } from "../../text";
import { Act } from "../../ui";
import { NewServiceKey } from "./Keys";

/** A new key, or another try, and in both cases the way on without it. */
export function ServiceNeed(p: { connection: string; cause: ServiceStop; children?: ReactNode }) {
  const which = { connection: p.connection };
  return (
    <div className="actions">
      {p.cause === "key" ? (
        <NewServiceKey connection={p.connection} label={t("Enter a new key")} primary />
      ) : (
        <Act op="connections.try_again" input={which} label={t("Try it now")} primary done={t("One of the tasks tries it now.")} />
      )}
      <Act op="connections.go_without" input={which} label={t("Go on without it")} done={t("They go on without it.")} />
      {p.children}
    </div>
  );
}
