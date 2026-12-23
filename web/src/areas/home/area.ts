import { House as Icon } from "lucide-react";
import { lazy } from "react";
import { t } from "../../text";
import type { Area } from "../../ui";
import { Badge } from "./Badge";

export const home: Area = {
  path: "home",
  name: t("What needs you"),
  icon: Icon,
  key: "h",
  page: lazy(() => import("./Home").then((m) => ({ default: m.Home }))),
  badge: Badge,
};
