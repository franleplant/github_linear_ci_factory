import type { VisibilityName } from "../../api/ops.gen";
import { t } from "../../text";

export const visibilities: [VisibilityName, string][] = [
  ["private", t("Only those invited")],
  ["organization", t("Everyone in the organization")],
  ["public", t("Anyone, also without an account")],
];
