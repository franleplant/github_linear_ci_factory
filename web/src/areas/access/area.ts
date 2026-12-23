import { Users } from "lucide-react";
import { lazy } from "react";
import { t } from "../../text";
import type { Area } from "../../ui";

export const members: Area = {
  path: "members",
  name: t("Members"),
  icon: Users,
  key: "m",
  page: lazy(() => import("./Members").then((m) => ({ default: m.Members }))),
};
