import { Flag } from "lucide-react";
import { t } from "../../text";
import { type Area, screen } from "../../ui";

export const firstSteps: Area = {
  path: "start",
  name: t("First steps"),
  icon: Flag,
  key: "f",
  page: screen(() => import("./Start").then((m) => m.Start)),
};
