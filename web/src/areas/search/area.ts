import { Search as Icon } from "lucide-react";
import { lazy } from "react";
import { t } from "../../text";
import type { Area } from "../../ui";

export const search: Area = {
  path: "search",
  name: t("Search"),
  icon: Icon,
  key: "s",
  page: lazy(() => import("./Search").then((m) => ({ default: m.Search }))),
};
