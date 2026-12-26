import { House as Icon } from "lucide-react";
import { t } from "../../text";
import { type Area, screen } from "../../ui";
import { Badge } from "./Badge";

export const home: Area = {
  path: "home",
  name: t("What needs you"),
  icon: Icon,
  key: "h",
  page: screen(() => import("./Home").then((m) => m.Home)),
  badge: Badge,
  pages: [{ name: t("Since you were away"), also: t("what happened did the agents do this week summary report last"), to: "/home/away" }],
};
