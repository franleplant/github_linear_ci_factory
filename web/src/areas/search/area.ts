import { Search as Icon } from "lucide-react";
import { t } from "../../text";
import { type Area, screen } from "../../ui";

export const search: Area = {
  path: "search",
  name: t("Search"),
  icon: Icon,
  key: "s",
  page: screen(() => import("./Search").then((m) => m.Search)),
};
