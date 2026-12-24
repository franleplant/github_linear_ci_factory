import { HeartPulse } from "lucide-react";
import { t } from "../../text";
import { type Area, screen } from "../../ui";

export const status: Area = {
  path: "status",
  name: t("Status"),
  icon: HeartPulse,
  key: "u",
  page: screen(() => import("./Status").then((m) => m.Status)),
};
