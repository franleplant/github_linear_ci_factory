import { Inbox as Icon } from "lucide-react";
import { t } from "../../text";
import { type Area, screen } from "../../ui";
import { Badge } from "./Badge";

export const inbox: Area = {
  path: "inbox",
  name: t("Notifications"),
  icon: Icon,
  key: "i",
  page: screen(() => import("./Pages").then((m) => m.Pages)),
  badge: Badge,
};
