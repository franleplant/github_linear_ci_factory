import { Plug } from "lucide-react";
import { t } from "../../text";
import { type Area, screen } from "../../ui";

export const programs: Area = {
  path: "programs",
  name: t("Connected programs"),
  icon: Plug,
  key: "n",
  page: screen(() => import("./Programs").then((m) => m.Programs)),
};
