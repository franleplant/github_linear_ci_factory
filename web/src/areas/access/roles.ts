import type { RoleName } from "../../api/ops.gen";
import { t } from "../../text";

export const roles: Record<RoleName, string> = {
  owner: t("Owner"),
  admin: t("Administrator"),
  member: t("Member"),
  guest: t("Guest"),
  outsider: t("Outsider"),
};
export const roleOptions = (["member", "guest", "admin", "owner"] as const).map((r) => ({ value: r, name: roles[r] }));
