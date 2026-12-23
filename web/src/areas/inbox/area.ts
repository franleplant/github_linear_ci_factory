import { Inbox as Icon } from "lucide-react";
import { lazy } from "react";
import { t } from "../../text";
import type { Area } from "../../ui";
import { Badge } from "./Badge";

export const inbox: Area = {
  path: "inbox",
  name: t("Inbox"),
  icon: Icon,
  key: "i",
  page: lazy(() => import("./Pages").then((m) => ({ default: m.Pages }))),
  badge: Badge,
};
