import { Plug } from "lucide-react";
import { lazy } from "react";
import { t } from "../../text";
import type { Area } from "../../ui";

export const programs: Area = {
  path: "programs",
  name: t("Connected programs"),
  icon: Plug,
  key: "p",
  page: lazy(() => import("./Programs").then((m) => ({ default: m.Programs }))),
};
